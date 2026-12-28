//! Splits programs into words and says what it found. Give it files or folders.
//!
//! It fails if a program does not come back exactly, so CI runs it over the programs
//! that come with AmiBlitz 3.

use std::{collections::BTreeMap, env, error::Error, fs, path::PathBuf};

use lang198x_blitz::{Profile, kinds, lex};
use lang198x_syntax::{CharSet, decode};

fn main() -> Result<(), Box<dyn Error>> {
    let mut pending: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let mut counts = BTreeMap::new();
    let mut programs = 0;
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path)? {
                pending.push(entry?.path());
            }
            continue;
        }
        if path.extension().is_none_or(|kind| kind != "ab3") {
            continue;
        }
        let source = decode(&fs::read(&path)?, CharSet::Latin1)?;
        let text = source.text();
        let mut end = 0;
        for token in lex(text, Profile::AMIBLITZ_3_15_0) {
            if token.range().start != end || token.range().is_empty() {
                return Err(format!("{}: text lost at byte {end}", path.display()).into());
            }
            end = token.range().end;
            *counts.entry(kinds::name(token.kind())).or_insert(0) += 1;
        }
        if end != text.len() {
            return Err(format!("{}: text lost at byte {end}", path.display()).into());
        }
        programs += 1;
    }
    if programs == 0 {
        return Err("no .ab3 programs found".into());
    }
    println!("{programs} programs");
    for (kind, count) in counts {
        println!("{count:9} {}", kind.unwrap_or("?"));
    }
    Ok(())
}
