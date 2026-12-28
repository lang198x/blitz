use crate::commands::{self, Command, Row};
use crate::words::{Vocabulary, Word, amiblitz};

/// The exact version of Blitz that a program is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    name: &'static str,
    vocabulary: Vocabulary,
    /// Sorted by the numbers of their words.
    commands: &'static [Row],
}

impl Profile {
    /// AmiBlitz 3.15.0, with all the libraries that are installed with it.
    ///
    /// The words come from the package at commit
    /// [`43c6ed1`](https://github.com/AmiBlitz/AmiBlitz3/tree/43c6ed110372f6b520eb7bf43cc8e6abf3a22e0c).
    pub const AMIBLITZ_3_15_0: Self = Self {
        name: "AmiBlitz 3.15.0",
        vocabulary: Vocabulary::new(amiblitz::WORDS, amiblitz::LIBRARIES),
        commands: commands::amiblitz::COMMANDS,
    };

    /// The name of the software and its version.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// Finds a word that this version knows. Capital letters matter.
    #[must_use]
    pub fn word(self, name: &str) -> Option<Word> {
        self.vocabulary.find(name)
    }

    /// Finds a command or a function. Capital letters matter.
    ///
    /// It gives `None` for a processor instruction such as `MOVE`.
    #[must_use]
    pub fn command(self, name: &str) -> Option<Command> {
        self.word(name).and_then(|word| self.command_of(word))
    }

    /// Every command and function that this version knows, in the order of the bytes of
    /// their names.
    pub fn commands(self) -> impl Iterator<Item = Command> {
        self.words().filter_map(move |word| self.command_of(word))
    }

    /// What is known of a word's values.
    pub(crate) fn command_of(self, word: Word) -> Option<Command> {
        let find = |row: &Row| row.0.cmp(&word.number());
        let at = self.commands.binary_search_by(find).ok()?;
        self.commands.get(at).map(|row| Command { word, row })
    }

    /// Every word that this version knows, in the order of their bytes.
    pub fn words(self) -> impl Iterator<Item = Word> {
        self.vocabulary.words()
    }
}
