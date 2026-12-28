#!/usr/bin/env python3
"""Make the table of AmiBlitz 3's commands from its own files.

    scripts/amiblitz-commands.py PATH_TO_AMIBLITZ3 > crates/blitz/src/commands/amiblitz.rs

Each file in `BlitzLibs` holds many libraries. A library starts with its size, and is an
Amiga program whose first part describes its commands. The macros that write those
descriptions are in AmiBlitz 3's
`Sourcecodes/Amiblitz3/BlitzLibs/Residents/blitzbasic/libmacs.ab3`.

The compiler's own words have no such description. Their help comes from
`Sourcecodes/Amiblitz3/Compiler/internal_commands.ab3`.
"""

import re
import struct
import subprocess
import sys
from pathlib import Path

FILES = ["baseLibs", "OsLibs", "csLibs", "utilLibs"]
# The libraries named `fpulib`, which hold instructions for processors, not commands.
INSTRUCTIONS = [217, 218]
# Where the commands start, after what describes the library itself.
FIRST_COMMAND = 0x30
END = 0xFFFF
# The bits of a command's kind.
CALLS_THE_SYSTEM = 4
OBJECT = 8
# This one is ours. It marks a name that `Free`, `Use` and the like can take.
HAS_OBJECTS = 16
LONG = 3


def word(data, at):
    return struct.unpack(">H", data[at : at + 2])[0]


def number(data, at):
    return struct.unpack(">I", data[at : at + 4])[0]


def libraries(data):
    """The code of each library in a file."""
    at = 0
    while size := number(data, at):
        program = data[at + 4 : at + 4 + size]
        at += 4 + size
        assert number(program, 0) == 0x3F3
        start = 20 + 4 * number(program, 8)
        assert number(program, start) == 0x3E9
        yield program[start + 8 : start + 8 + 4 * number(program, start + 4)]


class Reader:
    def __init__(self, data, at):
        self.data = data
        self.at = at

    def word(self):
        self.at += 2
        return word(self.data, self.at - 2)

    def text(self):
        end = self.data.index(0, self.at)
        text = self.data[self.at : end].decode("latin1")
        self.at = end + 1
        return text

    def even(self):
        self.at += self.at & 1

    def pairs(self):
        while self.word():
            self.at += 2


def forms(reader):
    """The ways to give a command its values: (first repeated, how many repeat, types)."""
    while (count := reader.word()) != END:
        length = count & 0xFF
        types = list(reader.data[reader.at : reader.at + length])
        reader.at += length
        reader.even()
        reader.pairs()
        reader.at += 12
        yield (count >> 12, count >> 8 & 7, types)


def commands(code):
    """The place, kind, forms, name and help of each command of a library."""
    reader = Reader(code, FIRST_COMMAND)
    place = 0
    rows = []
    while (kind := reader.word()) != END:
        place += 1
        reader.at += 4
        if kind == 0:
            # Code that has no name.
            reader.pairs()
            reader.at += 12
            continue
        if kind & CALLS_THE_SYSTEM:
            reader.at += 4
            start = reader.at
            while reader.data[reader.at] < 0x80:
                reader.at += 1
            found = [(0, 0, [LONG] * (reader.at - start))]
            reader.at += 1
            reader.even()
        elif kind == OBJECT:
            found = []
        else:
            found = list(forms(reader))
        reader.at += 6
        name, help_text = reader.text(), reader.text()
        reader.even()
        rows.append([place, kind, found, name, help_text])
    # A library that keeps numbered objects ends with a pointer to their name.
    name_at = number(code, reader.at)
    if name_at:
        objects = Reader(code, name_at).text()
        for row in rows:
            if row[3] == objects:
                row[1] |= HAS_OBJECTS
                break
        else:
            raise ValueError(objects)
    return rows


def quoted(text):
    text = text.strip().replace("\\", "\\\\").replace('"', '\\"').replace("\t", " ")
    assert text.isprintable(), text
    return f'"{text}"'


def main():
    root = Path(sys.argv[1])
    words = Path(__file__).parent.parent / "crates/blitz/src/words/amiblitz.rs"
    known = {
        int(code, 16): name
        for name, code in re.findall(r'\("([^"]+)", 0x([0-9A-F]+)\)', words.read_text())
    }
    rows = {}
    for file in FILES:
        for code in libraries((root / "BlitzLibs" / file).read_bytes()):
            library = word(code, 4)
            if library >= 0x8000 or library in INSTRUCTIONS:
                # Only other libraries use those from 0x8000.
                continue
            for place, kind, found, name, help_text in commands(code):
                token = 0x8000 + (library << 7) + place
                # A few commands are not in AmiBlitz 3's list of words, so no program can
                # use them.
                if known.get(token) == name:
                    assert token not in rows, name
                    rows[token] = (kind, found, help_text)
    source = root / "Sourcecodes/Amiblitz3/Compiler/internal_commands.ab3"
    built_in = re.findall(r'^!token\{\$(\w+),"([^"]*)","([^"]*)"', source.read_text("latin1"), re.M)
    for code, name, help_text in built_in:
        token = 0x8000 + int(code, 16)
        assert known[token] == name
        rows[token] = (0, [], help_text.replace("\\22", '"'))
    missing = [
        name
        for token, name in known.items()
        if token >= 0x8100 and token not in rows and (token & 0x7FFF) >> 7 not in INSTRUCTIONS
    ]
    assert not missing, missing
    commit = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"], capture_output=True, check=True, text=True
    ).stdout.strip()

    print("// Made by scripts/amiblitz-commands.py. Do not edit.")
    print("//")
    print("// From AmiBlitz 3, https://github.com/AmiBlitz/AmiBlitz3, at commit")
    print(f"// {commit}, which is GPL-2.0-or-later.")
    print()
    print("use super::{Form as F, Row as R};")
    print()
    print("/// Each command, in the order of the numbers of their words.")
    print("#[rustfmt::skip]")
    print("pub(crate) const COMMANDS: &[R] = &[")
    for token, (kind, found, help_text) in sorted(rows.items()):
        shown = ", ".join(f"F({first}, {count}, &{types})" for first, count, types in found)
        print(f"    R(0x{token:04X}, 0x{kind:X}, &[{shown}], {quoted(help_text)}),")
    print("];")


main()
