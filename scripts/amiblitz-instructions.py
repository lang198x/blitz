#!/usr/bin/env python3
"""Make the table of AmiBlitz 3's 68000 instructions from its own source.

    scripts/amiblitz-instructions.py PATH_TO_AMIBLITZ3 > crates/blitz/src/instructions/table.rs

AmiBlitz 3 has a line for each instruction in
`Sourcecodes/Amiblitz3/Compiler/internal_commands.ab3`, such as:

    !a{$0040,"ADDQ", $5000, #imm, $1ff,15,15, 0, 3, 6,#sall,0,1}

Its parts are the instruction's number, its name, its opcode, the operands that it takes
first and second, where they go in the opcode, its sizes, the routine that checks it, and
what is special about its value. This keeps what decides whether a program is accepted.
"""

import re
import subprocess
import sys
from pathlib import Path

SOURCE = "Sourcecodes/Amiblitz3/Compiler/internal_commands.ab3"
# What is special about a value: the last part of a line.
VALUES = {0: "Any", 1: "Count", 2: "Any", 3: "Byte", 4: "Trap", 5: "Any"}


def value(text, constants):
    """Work out a sum such as `#all AND #nan`."""
    total = None
    for part in text.replace(" ", "").split("AND"):
        if part.startswith("#"):
            number = constants[part[1:]]
        elif part.startswith("$"):
            number = int(part[1:], 16)
        else:
            number = int(part)
        total = number if total is None else total & number
    return total


def main():
    root = Path(sys.argv[1])
    text = (root / SOURCE).read_text("latin1")
    constants = {}
    for name, number in re.findall(r"^#(\w+)\s*=\s*(\$?\w+)", text, re.M):
        constants[name] = value(number, {})
    rows = []
    for line in re.findall(r"^!a\{([^}\n]*)", text, re.M):
        parts = [part.strip() for part in line.split(";")[0].split(",")]
        name = parts[1].strip('"')
        first, second, sizes = (value(parts[at], constants) for at in (3, 4, 10))
        check = parts[11].lstrip("_").removesuffix("chk").capitalize()
        special = value(parts[12], constants)
        special = VALUES[0 if special & 0x8000 else special]
        check = check if check != "0" else "None"
        rows.append((name, first, second, sizes, check, special))
    assert len(rows) == 118 == len({row[0] for row in rows})
    commit = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"], capture_output=True, check=True, text=True
    ).stdout.strip()
    print("// Made by scripts/amiblitz-instructions.py. Do not edit.")
    print("//")
    print("// From AmiBlitz 3, https://github.com/AmiBlitz/AmiBlitz3, at commit")
    print(f"// {commit}, which is GPL-2.0-or-later.")
    print()
    print("use super::{Check, Instruction, Value};")
    print()
    print("/// Each instruction, in the order of their names.")
    print("pub(super) const INSTRUCTIONS: &[Instruction] = &[")
    for name, first, second, sizes, check, special in sorted(rows):
        print("    Instruction {")
        print(f'        name: "{name}",')
        print(f"        first: 0x{first:04X},")
        print(f"        second: 0x{second:04X},")
        print(f"        sizes: 0x{sizes:03X},")
        print(f"        check: Check::{check},")
        print(f"        value: Value::{special},")
        print("    },")
    print("];")


main()
