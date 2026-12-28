//! The words that each version knows, and the libraries they come from.

pub(crate) mod amiblitz;
pub(crate) mod blitz_basic;

/// The numbers from here up belong to libraries. Those below are the compiler's own, and
/// fill the space of two libraries.
const FIRST_LIBRARY: u16 = 0x8100;

/// A word that a version of Blitz knows: a command, a function, an operator such as
/// `AND`, or a processor instruction such as `MOVE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word {
    name: &'static str,
    number: u16,
    library: Option<&'static str>,
}

impl Word {
    /// The word, spelled as Blitz spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// The number that stands for the word in a tokenised program.
    #[must_use]
    pub const fn number(self) -> u16 {
        self.number
    }

    /// Whether the compiler itself knows the word, so that it needs no library.
    #[must_use]
    pub const fn is_built_in(self) -> bool {
        self.number < FIRST_LIBRARY
    }

    /// The library that the word comes from, as AmiBlitz 3 names it.
    ///
    /// It is `None` for a word that is built in, for the words of the one library that
    /// AmiBlitz 3's own list does not name, and for every word of Blitz Basic 2.
    #[must_use]
    pub const fn library(self) -> Option<&'static str> {
        self.library
    }
}

/// The words of a version that needs their capital letters to be right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Vocabulary {
    /// Sorted by name.
    words: &'static [(&'static str, u16)],
    /// Sorted by number.
    libraries: &'static [(u16, &'static str)],
}

impl Vocabulary {
    pub(crate) const fn new(
        words: &'static [(&'static str, u16)],
        libraries: &'static [(u16, &'static str)],
    ) -> Self {
        Self { words, libraries }
    }

    pub(crate) fn find(self, name: &str) -> Option<Word> {
        let at = self.words.binary_search_by(|word| word.0.cmp(name)).ok()?;
        self.words.get(at).map(|&word| self.word(word))
    }

    pub(crate) fn words(self) -> impl Iterator<Item = Word> {
        self.words.iter().map(move |&word| self.word(word))
    }

    fn word(self, (name, number): (&'static str, u16)) -> Word {
        let library = (number >= FIRST_LIBRARY)
            .then_some((number & 0x7FFF) >> 7)
            .and_then(|id| self.libraries.binary_search_by_key(&id, |l| l.0).ok())
            .and_then(|at| self.libraries.get(at))
            .map(|library| library.1);
        Word {
            name,
            number,
            library,
        }
    }
}
