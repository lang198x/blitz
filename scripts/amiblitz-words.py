#!/usr/bin/env python3
"""Make the table of AmiBlitz 3's words from its own files.

    scripts/amiblitz-words.py PATH_TO_AMIBLITZ3 > crates/blitz/src/words/amiblitz.rs

AmiBlitz 3 keeps every word that it knows in `System/TokenList.hashmap`, with the
number that stands for the word in a tokenised program. The number's upper bits say
which library the word comes from. `System/token_mapping_libs.txt` names the libraries.

The layout of the hashmap is in AmiBlitz 3's
`Sourcecodes/Includes/hashmap.include.ab3`.
"""

import re
import struct
import subprocess
import sys
from pathlib import Path

# The compiler's own words, in `internal_commands.ab3`, fill the space of two libraries.
# The names that the list gives to those two do not apply to them.
BUILT_IN = {0, 1}


def number(data, at):
    return struct.unpack(">I", data[at : at + 4])[0]


def read_words(path):
    data = path.read_bytes()
    table = data.index(b"MAPT")
    at = table + 8 + number(data, table + 4)
    assert data[:4] == b"HMAP" and data[at : at + 4] == b"TANK"
    end = at + 8 + number(data, at + 4)
    at += 8
    words = []
    while at < end:
        stop = at + 4 + number(data, at)
        at += 4
        while at < stop:
            length = number(data, at)
            name = data[at + 4 : at + 4 + length].decode("ascii")
            at += 4 + length
            assert number(data, at) == 2
            words.append((name, struct.unpack(">H", data[at + 4 : at + 6])[0]))
            at += 6
    assert len(words) == number(data, data.index(b"ITEM") + 4)
    return sorted(words)


def main():
    root = Path(sys.argv[1])
    words = read_words(root / "System/TokenList.hashmap")
    lines = (root / "System/token_mapping_libs.txt").read_text("latin1").splitlines()
    names = [line.split(";")[0].strip() for line in lines]
    used = sorted({(code & 0x7FFF) >> 7 for _, code in words} - BUILT_IN)
    commit = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"], capture_output=True, check=True, text=True
    ).stdout.strip()

    print("// Made by scripts/amiblitz-words.py. Do not edit.")
    print("//")
    print("// From AmiBlitz 3, https://github.com/AmiBlitz/AmiBlitz3, at commit")
    print(f"// {commit}, which is GPL-2.0-or-later.")
    print()
    print("/// Each word and its number, in the order of their bytes.")
    print("pub(crate) const WORDS: &[(&str, u16)] = &[")
    for name, code in words:
        assert re.fullmatch(r"[A-Za-z][A-Za-z0-9_.]*[$#]?", name), name
        print(f'    ("{name}", 0x{code:04X}),')
    print("];")
    print()
    print("/// The number of each library that has words, and its name.")
    print("pub(crate) const LIBRARIES: &[(u16, &str)] = &[")
    for library in used:
        name = names[library] if library < len(names) else "* unused"
        if not name.startswith("* unused"):
            print(f'    ({library}, "{name}"),')
    print("];")


main()
