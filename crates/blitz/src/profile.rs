use crate::words::{Vocabulary, Word, amiblitz};

/// The exact version of Blitz that a program is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    name: &'static str,
    vocabulary: Vocabulary,
}

impl Profile {
    /// AmiBlitz 3.15.0, with all the libraries that are installed with it.
    ///
    /// The words come from the package at commit
    /// [`43c6ed1`](https://github.com/AmiBlitz/AmiBlitz3/tree/43c6ed110372f6b520eb7bf43cc8e6abf3a22e0c).
    pub const AMIBLITZ_3_15_0: Self = Self {
        name: "AmiBlitz 3.15.0",
        vocabulary: Vocabulary::new(amiblitz::WORDS, amiblitz::LIBRARIES),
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

    /// Every word that this version knows, in the order of their bytes.
    pub fn words(self) -> impl Iterator<Item = Word> {
        self.vocabulary.words()
    }
}
