//! The words of Blitz Basic 2, and how its editor finds them.
//!
//! Source: `tokit2` in the editor's own source, `ted.s`, read for facts only. Trials in
//! Blitz Basic 2.10 confirmed each rule.

use std::{collections::HashMap, ops::Range, sync::OnceLock};

use format198x_commodore_amiga_blitz::Version;

use super::Word;

/// Every word of version 2.10, in the order of the bytes of their names.
pub(crate) fn words() -> &'static [Word] {
    static WORDS: OnceLock<Vec<Word>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let commands = Version::BlitzBasic2_10.commands().iter();
        let mut words: Vec<_> = commands
            .map(|command| Word {
                name: command.name(),
                number: command.number(),
                library: None,
            })
            .collect();
        words.sort_by_key(|word| (word.name, word.number));
        words
    })
}

/// The words that start with each letter, in the order that the editor tries them.
fn by_letter() -> &'static HashMap<u8, Vec<Word>> {
    static LETTERS: OnceLock<HashMap<u8, Vec<Word>>> = OnceLock::new();
    LETTERS.get_or_init(|| {
        let mut letters: HashMap<u8, Vec<Word>> = HashMap::new();
        for &word in words() {
            let first = word.name.bytes().next().unwrap_or_default();
            let same = letters.entry(first.to_ascii_lowercase()).or_default();
            same.push(word);
        }
        for same in letters.values_mut() {
            // The first that fits wins, so the order matters. `Edit$` has a lower number
            // than `Edit`, but `AMIGA` hides `Amiga2Date_`, which nobody can type.
            same.sort_by_key(|word| word.number);
        }
        letters
    })
}

/// The word with this number.
pub(crate) fn numbered(number: u16) -> Option<Word> {
    let command = Version::BlitzBasic2_10.command(number)?;
    Some(Word {
        name: command.name(),
        number,
        library: None,
    })
}

/// Finds a word. Capital letters do not matter.
pub(crate) fn find(name: &str) -> Option<Word> {
    let first = name.bytes().next()?.to_ascii_lowercase();
    let mut same = by_letter().get(&first)?.iter().copied();
    same.find(|word| word.name.eq_ignore_ascii_case(name))
}

/// The word at the start of some text, if a letter or a `_` does not follow it.
fn starting(text: &[u8]) -> Option<Word> {
    let mut same = by_letter().get(&text.first()?.to_ascii_lowercase())?.iter();
    let found = same.find(|word| {
        let start = text.get(..word.name.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(word.name.as_bytes()))
            && !text.get(word.name.len()).is_some_and(|&next| is_name(next))
    });
    found.copied()
}

const fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

/// Each word in a program that the editor would find, and where it is.
///
/// The editor also finds words in some strings and comments, because it can take the
/// character after a `$` for part of a number.
pub(crate) fn places(text: &str) -> Vec<(Range<usize>, Word)> {
    let mut found = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let line_end = line.trim_end_matches('\n').as_bytes();
        find_in_line(line_end, start, &mut found);
        start += line.len();
    }
    found
}

fn find_in_line(line: &[u8], start: usize, found: &mut Vec<(Range<usize>, Word)>) {
    let mut at = 0;
    let mut in_string = false;
    while let Some(&byte) = line.get(at) {
        if byte == b'"' {
            in_string = !in_string;
            at += 1;
        } else if in_string {
            at += 1;
        } else if byte.is_ascii_alphabetic() {
            if let Some(word) = starting(&line[at..]) {
                let end = at + word.name.len();
                found.push((start + at..start + end, word));
                at = end;
            } else {
                at = after_a_name(line, at);
            }
        } else if matches!(byte, b'_' | b'.' | b'\\') {
            at = after_a_name(line, at);
        } else if byte == b';' {
            return;
        } else if byte == b'$' {
            let digits = line[at + 1..].iter();
            at += 1 + digits.take_while(|digit| digit.is_ascii_hexdigit()).count();
            // The editor does not look at the character that ends the number, so it
            // finds the `Ext` in `$12Next`.
            at += 1;
        } else {
            at += 1;
        }
    }
}

/// Moves past one character, and past any letters after it.
fn after_a_name(line: &[u8], at: usize) -> usize {
    let letters = line[at + 1..].iter();
    at + 1
        + letters
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count()
}
