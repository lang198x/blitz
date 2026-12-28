//! Reads programs and prints what the parser says about them. Give it files or folders.
//!
//! It fails if a program does not come back exactly, so CI runs it over the programs
//! that come with AmiBlitz 3.

use std::{collections::BTreeMap, env, error::Error, fs, path::PathBuf};

use lang198x_blitz::{Profile, parse};
use lang198x_syntax::{CharSet, DiagnosticKind, decode};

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
        let found = parse(text, Profile::AMIBLITZ_3_15_0)?;
        if found.tree().text() != text {
            return Err(format!("{}: text lost", path.display()).into());
        }
        for problem in found.diagnostics() {
            *counts.entry(format!("{:?}", problem.kind())).or_insert(0) += 1;
            if problem.kind() == DiagnosticKind::Invalid {
                let start = usize::try_from(problem.range().start().get())?;
                let line = text[..start].matches('\n').count();
                let shown = text.lines().nth(line).unwrap_or("").trim();
                let message = problem.message();
                println!("{}:{}: {message}: {shown}", path.display(), line + 1);
            }
        }
        programs += 1;
    }
    if programs == 0 {
        return Err("no .ab3 programs found".into());
    }
    eprintln!("{programs} programs: {counts:?}");
    Ok(())
}
