//! Lists programs that Blitz Basic 2 saved, splits each line again, and checks that it
//! finds the commands that the file holds. Then it reads the program with the file's own
//! commands, and prints what is invalid and where. Give it files or folders.
//!
//! It fails if it misses a command, or if the tree loses any text. It can find more than the
//! file holds, because a name such as `date$` became a command in a later version. A
//! program saved as plain text is only read.
//!
//! CI runs it over the public programs in <https://github.com/nitrologic/blitz2>.

use std::{
    collections::BTreeSet,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use format198x_commodore_amiga_blitz::{Program, TokenKind, Version};
use lang198x_blitz::{Profile, SavedProgram, lex};
use lang198x_syntax::DiagnosticKind;

fn main() -> Result<(), Box<dyn Error>> {
    let mut pending: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let (mut programs, mut plain, mut commands, mut unnamed) = (0, 0, 0, 0);
    let (mut missed, mut extra, mut invalid) = (0, 0, 0);
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path)? {
                pending.push(entry?.path());
            }
            continue;
        }
        let kind = path.extension().map(|kind| kind.to_ascii_lowercase());
        if kind.is_none_or(|kind| kind != "bb" && kind != "bb2") {
            continue;
        }
        let bytes = fs::read(&path)?;
        invalid += usize::from(!check(&path, &bytes)?);
        if bytes.is_ascii() {
            plain += 1;
            continue;
        }
        for (number, line) in Program::new(&bytes).lines().enumerate() {
            let listing = line.list(Version::BlitzBasic2_10);
            let mut text = String::new();
            let mut held = BTreeSet::new();
            for (token, piece) in line.tokens().zip(listing.pieces()) {
                if let TokenKind::Command(command) = token.kind() {
                    commands += 1;
                    if piece.is_named() {
                        held.insert((text.chars().count(), command));
                    } else {
                        unnamed += 1;
                    }
                }
                text.extend(piece.text().iter().map(|&byte| char::from(byte)));
            }
            let found: BTreeSet<_> = lex(&text, Profile::BLITZ_BASIC_2_10)
                .iter()
                .filter_map(|token| {
                    let start = text[..token.range().start].chars().count();
                    Some((start, token.word()?.number()))
                })
                .collect();
            if found != held {
                missed += held.difference(&found).count();
                extra += found.difference(&held).count();
                println!("{}:{}: {text}", path.display(), number + 1);
            }
        }
        programs += 1;
    }
    if programs == 0 {
        return Err("no saved programs found".into());
    }
    eprintln!(
        "{programs} programs and {plain} in plain text, {commands} commands, {unnamed} without a name, \
         {missed} missed, {extra} found where the file has none; {invalid} programs have \
         something invalid"
    );
    if missed > 0 {
        return Err("a command was missed".into());
    }
    Ok(())
}

/// Reads a program, and says whether it has nothing invalid.
fn check(path: &Path, bytes: &[u8]) -> Result<bool, Box<dyn Error>> {
    let program = SavedProgram::new(bytes);
    let text = program.text();
    let read = program.parse()?;
    if read.tree().text() != text {
        return Err(format!("{}: text lost", path.display()).into());
    }
    let problems = read.diagnostics().iter();
    let mut wrong = problems.filter(|one| one.kind() == DiagnosticKind::Invalid);
    let Some(first) = wrong.next() else {
        return Ok(true);
    };
    let at = first.range().start();
    let line = text[..usize::try_from(at.get())?].matches('\n').count();
    let byte = program.file_offset(at).ok_or("a report outside the file")?;
    println!(
        "{}:{} (byte {byte}): {} ({} invalid): {}",
        path.display(),
        line + 1,
        first.message(),
        wrong.count() + 1,
        text.lines().nth(line).unwrap_or("").trim()
    );
    Ok(false)
}
