# lang198x-blitz

[![CI](https://github.com/lang198x/blitz/actions/workflows/ci.yml/badge.svg)](https://github.com/lang198x/blitz/actions/workflows/ci.yml)

Reads Blitz Basic source for [Lang198x](https://github.com/lang198x), for command-line
tools and editors. It reads **AmiBlitz 3** and **Blitz Basic 2**.

The [design](https://github.com/lang198x/lang198x/blob/main/docs/plans/blitz-front-end.md)
says what will be built, in which order, and what is left out.

Status: early. It reads the Blitz language and the commands of each version's own
libraries, and 68000 assembly, for AmiBlitz 3.15.0 and Blitz Basic 2.10.

## What it does

- `lex` splits a program into words, names, numbers, strings and symbols, and keeps every
  byte.
- `parse` builds a [syntax tree](https://github.com/lang198x/syntax) and says what is
  wrong. It reads expressions, assignments, variables, constants, `DEFTYPE`, `Dim`,
  `NEWTYPE`, blocks, labels, jumps, procedures, macros, conditional compiling, commands and
  functions. `ast` has a typed view of each.
- `parse` also checks the program as a whole: that each block has both its ends, that each
  label is there once, and that a procedure comes before its calls and gets the right
  values.
- `parse` checks that each array and each type is made earlier in the text, that a procedure
  has `SHARED` for the arrays that it uses, and that no type is made twice.
- `parse` checks that each variable and array keeps its type, that an array keeps its number
  of sizes, and that each item, such as `x` in `ship\x`, is in the type. It follows
  `USEPATH`, so it checks `\x` too.
- `parse` checks that strings and numbers are not mixed, that each constant is made before
  its use, and that numbers are not too big.
- `parse` reads the assembly in a program. It checks each instruction's size and operands,
  the numbers that must fit in it, and the labels that it uses.
- `parse` checks each command and function too: how many values it has, which must be
  strings, arrays or variables, and whether it can be a statement or give a value.
- `Profile::command` gives what is known of a command: each way to give it values, the
  types, what it gives, and AmiBlitz 3's own line of help. An editor can use it for
  completion and hints.
- `value_at` says which command and which value a place in the text is in, for hints as
  someone types. The line can be half finished.
- `Profile::word` looks up a word. It knows all 4,652 that AmiBlitz 3.15.0 has with the
  libraries that are installed with it, and says which library each comes from.

AmiBlitz 3's words depend on capital letters: `Print` is a command and `print` is a name.
A digit next to a word hides it, so AmiBlitz 3 does not see the `LSL` in `1LSL 7`.

## Blitz Basic 2.10

`Profile::BLITZ_BASIC_2_10` splits a program as the original editor does, with the 1,821
words that version 2.10 has. The words follow other rules than in AmiBlitz 3:

- **Capital letters do not matter.** `print` is `Print`.
- **A digit does not hide the word after it.** `1LSL10` has the word `LSL`.
- **The character after a hexadecimal number is skipped.** `$12Next` has the word `EXT`, so
  put a space there.
- **The first word in the editor's list wins.** `AMIGA` comes before `Amiga2Date_`, so
  nobody can type `Amiga2Date_`.

The grammar is nearly AmiBlitz 3's, with the same order of arithmetic. These are the main
differences in version 2.10:

- **It has no `<<`, `>>`, `ROL` or `ROR`, and no `(.w)`** to change the type of a value.
- **Lines cannot be joined** with `@@`.
- **A label needs its colon** if a statement follows it, and it cannot be a number.
- **A procedure takes 6 values at most,** and each call must give them all.
- **The value of a `Function` must be used.** A call cannot stand on its own.
- **`a(0)=1,2` is an error.** Only an item of a `NEWTYPE` can take several values.
- **Text in `Data$` without quotes goes on to the next comma,** even past a colon.
- **`SHARED` only works in a procedure.**

**Programs that call their own procedures may need `RunErrsOff` first.** On our copies of
version 2.10, the debugger file `defaultdbug` is older than the debug library, and has no
part for procedures. With the debugger on, a program stops at its first call.

`Profile::command` has no line of help for this version. A listing shows a command that has
no name as its number, such as `?$9B01?`, and `parse` says "unknown" for it.

### Saved programs

Blitz Basic 2 saves a program with a number for each command. `SavedProgram` reads such a
file directly:

```rust
use lang198x_blitz::SavedProgram;

let bytes = std::fs::read("Example.bb2")?;
let program = SavedProgram::new(&bytes);
for problem in program.parse()?.diagnostics() {
    let at = program.file_offset(problem.range().start());
    println!("byte {at:?}: {}", problem.message());
}
```

The file says which words are commands. So a program from before version 2.10 can use a
name such as `date$`, though that is a command when it is typed into 2.10. The original
compiler does the same.

## What the reports mean

`parse` sorts what it finds into three kinds:

| Kind | Meaning |
|---|---|
| Invalid | The version of Blitz in the profile refuses it |
| Unsupported | We do not read this part yet |
| Unknown | It depends on a macro, on another file, or on a library that we do not have |

## Blitz is not like other BASICs

- **The order of arithmetic is its own.** From first to last: `BitTst` and its family,
  `^`, shifts, `&` with `|` and `MOD`, `*` with `/`, `+` with `-`, comparisons, then `AND`
  with `OR` and `EOR`. So `2*3&1` is 2.
- **`NOT` takes everything after it.** `NOT a AND b` means `NOT (a AND b)`.
- **`=<` means "not equal".** `<=` means "less than or equal".
- **`a+1` on its own means `a=a+1`.**
- **Blocks can overlap.** A `Repeat` can start inside an `If` and finish after its `End If`.
  Only `If` and `While` must nest.
- **Commands count their values.** `InitBank 0,100` is an error, because `InitBank` needs
  three. A function needs brackets round its values, and a command cannot have them.
- **A string can stand for a number.** Where a command takes a long, a string gives its
  address, so `InitBank 0,"a",0` compiles.
- **`Then` is optional.** `If a=1 b=2` works.
- **`Goto` cannot use a local label** such as `'loop`. Only assembly can.

## What `parse` leaves alone

- **Macros are not expanded, and other files are not opened.** If either could hold what is
  missing, `parse` says "unknown".
- **Both parts of a `CNIF` are read.** AmiBlitz 3 ignores the part that it leaves out, so it
  accepts mistakes there that `parse` reports. An array or a type that is missing there is
  only "unknown".
- **A type that the program never makes is "unknown".** AmiBlitz 3 and Blitz Basic 2.10 can
  load types from a resident file, and a file that includes this one can have it. A type
  that is made too late is invalid.
- **A constant that the program never makes is "unknown",** for the same reasons.
- **A constant is not worked out.** `ADDQ #a,d0` is not checked if `#a` is 9.
- **A variable that the program never gives a type has an "unknown" one.** Both originals
  use the last `DEFTYPE`, or `.q`. But a file that includes this one can give it another
  type, so `a=1` and then `a.w=2` is only "unknown".
- **`Frob(1)` is "unknown" as a value** if there is no `Dim Frob()`. It could be a function
  from a library that we do not have. `Frob(1)=2` is invalid.
- **Only 68000 instructions are read,** with the few of the 68020's that AmiBlitz 3 adds to
  them. Those of the floating-point unit and the PowerPC are "unsupported".
- **How far a jump goes is not checked.** `BRA.s` can only reach a label that is near.
- **`Dc.s 1.5` and `Dc.d 1.5` have had no trial.** `parse` accepts them because AmiBlitz 3's
  source does, but they stopped the compiler in our emulator.
- **Options are not known.** AmiBlitz 3 can require each variable to be declared. It can also
  let a jump leave a procedure, a number have more digits, or a label do without its colon
  before a command. The program does not say which options it needs, so the last three are
  "unknown".

## How it was checked

- **Against a second copy of the rules.** We wrote AmiBlitz 3's rules out again in another
  language. Both copies found the same 293,628 words in 1,103 programs.
- **Against programs that a Blitz editor had tokenised.** AmiBlitz 3 comes with 134 of
  them, with 2,337 words. We missed 501: 495 touch a digit, which the older editor
  allowed, and 6 are in comments.
- **Against Blitz Basic 2.10 itself.** We loaded 1,756 lines into its editor in Emu198x, and
  had it save them. We find the same words in every line.
  [`words-2.10.tsv`](crates/blitz/tests/words-2.10.tsv) records them. We leave out 20 words
  that the editor finds inside strings and comments.
- **Against programs that Blitz Basic 2 saved.** CI lists the public programs in
  [nitrologic/blitz2](https://github.com/nitrologic/blitz2), splits them again, and checks
  that we find every command that has a name. We also find some that the files do not hold,
  mostly names such as `date$` that are commands in 2.10.
- **Against Blitz Basic 2.10's own compiler.** We compiled and ran 2,705 small programs in
  its editor. [`trials-2.10.txt`](crates/blitz/tests/trials-2.10.txt) records them. `parse`
  accepts 1,314 of the 1,315 that it accepted. Of the 1,390 that it refused, it calls 1,195
  invalid, 165 have something "unknown", and it misses 30. The accepted one that we refuse
  has a mistake in a part that `CNIF` leaves out.
- **Nothing is lost.** CI splits every text program that comes with AmiBlitz 3, and
  checks that no byte is missing.
- **Against AmiBlitz 3 itself.** We compiled and ran 2,089 small programs in AmiBlitz 3.15.0,
  in the Emu198x emulator. [`trials.txt`](crates/blitz/tests/trials.txt) records what
  each one did, and a test compares it with what `parse` says. It accepts 1,017 of the
  1,022 that AmiBlitz 3 accepted. One of the others has a mistake in a part that `CNIF`
  leaves out, three use a number as a variable, and one is `Dc.l x(a0)`. Of the 1,067 that
  AmiBlitz 3 refused, it calls 883 invalid, 150 have something "unknown", and it misses 34.
- **Against real programs.** `parse` calls something invalid in 89 of the 1,096 programs
  that come with AmiBlitz 3. Most of those are C headers that were never fully converted.
  It does so in 9 of the 239 public Blitz Basic 2 programs, read as saved. Those we looked
  into use an older version's syntax or have a mistake that 2.10 refuses too.

## Licence

GPL-2.0-or-later. See [`LICENSE`](LICENSE).

The words of Blitz Basic 2.10 come from
[`format198x-commodore-amiga-blitz`](https://crates.io/crates/format198x-commodore-amiga-blitz),
which has only names, numbers and the types of values. Nothing is copied from the source of
Blitz Basic 2, which states no licence.

The tables of words, commands and instructions, with their help, are made from
[AmiBlitz 3](https://github.com/AmiBlitz/AmiBlitz3), which is also GPL-2.0-or-later, by
[`scripts/amiblitz-words.py`](scripts/amiblitz-words.py),
[`scripts/amiblitz-commands.py`](scripts/amiblitz-commands.py) and
[`scripts/amiblitz-instructions.py`](scripts/amiblitz-instructions.py).
