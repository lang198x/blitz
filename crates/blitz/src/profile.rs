use crate::commands::{self, Command, Row};
use crate::words::{Vocabulary, Word, amiblitz, blitz_basic};

/// The exact version of Blitz that a program is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    name: &'static str,
    language: Language,
}

/// What a profile knows, which decides how a program is split and read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language {
    AmiBlitz {
        vocabulary: Vocabulary,
        /// Sorted by the numbers of their words.
        commands: &'static [Row],
    },
    BlitzBasic2,
}

impl Profile {
    /// AmiBlitz 3.15.0, with all the libraries that are installed with it.
    ///
    /// The words come from the package at commit
    /// [`43c6ed1`](https://github.com/AmiBlitz/AmiBlitz3/tree/43c6ed110372f6b520eb7bf43cc8e6abf3a22e0c).
    pub const AMIBLITZ_3_15_0: Self = Self {
        name: "AmiBlitz 3.15.0",
        language: Language::AmiBlitz {
            vocabulary: Vocabulary::new(amiblitz::WORDS, amiblitz::LIBRARIES),
            commands: commands::amiblitz::COMMANDS,
        },
    };

    /// Blitz Basic 2.10, from 1995, with the libraries that came with it.
    ///
    /// The words come from
    /// [`format198x-commodore-amiga-blitz`](https://docs.rs/format198x-commodore-amiga-blitz).
    /// Only [`lex`](crate::lex) reads this version so far: [`parse`](crate::parse) reports
    /// that it does not know the grammar.
    pub const BLITZ_BASIC_2_10: Self = Self {
        name: "Blitz Basic 2.10",
        language: Language::BlitzBasic2,
    };

    /// The name of the software and its version.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// Whether `parse` knows this version's grammar.
    pub(crate) const fn has_a_grammar(self) -> bool {
        matches!(self.language, Language::AmiBlitz { .. })
    }

    /// Whether the editor of this version finds words as Blitz Basic 2 does.
    pub(crate) const fn is_blitz_basic_2(self) -> bool {
        matches!(self.language, Language::BlitzBasic2)
    }

    /// Finds a word that this version knows. Capital letters matter in AmiBlitz 3, and do
    /// not in Blitz Basic 2.
    #[must_use]
    pub fn word(self, name: &str) -> Option<Word> {
        match self.language {
            Language::AmiBlitz { vocabulary, .. } => vocabulary.find(name),
            Language::BlitzBasic2 => blitz_basic::find(name),
        }
    }

    /// Finds a command or a function, as [`word`](Self::word) finds a word.
    ///
    /// It gives `None` for a processor instruction such as `MOVE`, and for every word of
    /// Blitz Basic 2, whose values are not known here yet.
    #[must_use]
    pub fn command(self, name: &str) -> Option<Command> {
        self.word(name).and_then(|word| self.command_of(word))
    }

    /// Every command and function whose values are known, in the order of the bytes of
    /// their names.
    pub fn commands(self) -> impl Iterator<Item = Command> {
        self.words().filter_map(move |word| self.command_of(word))
    }

    /// What is known of a word's values.
    pub(crate) fn command_of(self, word: Word) -> Option<Command> {
        let Language::AmiBlitz { commands, .. } = self.language else {
            return None;
        };
        let find = |row: &Row| row.0.cmp(&word.number());
        let at = commands.binary_search_by(find).ok()?;
        commands.get(at).map(|row| Command { word, row })
    }

    /// Every word that this version knows, in the order of their bytes.
    pub fn words(self) -> impl Iterator<Item = Word> {
        let (one, other) = match self.language {
            Language::AmiBlitz { vocabulary, .. } => (Some(vocabulary.words()), None),
            Language::BlitzBasic2 => (None, Some(blitz_basic::words().iter().copied())),
        };
        one.into_iter().flatten().chain(other.into_iter().flatten())
    }
}
