//! What the commands of Blitz Basic 2 take and give.

use std::sync::OnceLock;

use format198x_commodore_amiga_blitz::{Command, Form as Given, Version};

use super::{Form, Row};

/// The commands of version 2.10, sorted by number.
pub(crate) fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| Version::BlitzBasic2_10.commands().iter().map(row).collect())
}

fn row(command: &Command) -> Row {
    let forms: Vec<Form> = command.forms().iter().map(form).collect();
    let kind = u16::from_be_bytes([command.gives(), command.kind()]);
    // Each row is made once and kept, so this memory is never wanted back.
    Row(command.number(), kind, forms.leak(), "")
}

fn form(form: &Given) -> Form {
    let group = form.repeats().unwrap_or_default();
    let small = |number| u8::try_from(number).unwrap_or(u8::MAX);
    Form(small(group.start), small(group.len()), form.values())
}
