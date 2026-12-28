# lang198x-blitz

[![CI](https://github.com/lang198x/blitz/actions/workflows/ci.yml/badge.svg)](https://github.com/lang198x/blitz/actions/workflows/ci.yml)

Reads Blitz Basic source for [Lang198x](https://github.com/lang198x), for command-line
tools and editors. It starts with **AmiBlitz 3**. **Blitz Basic 2** will follow as a
second dialect of the same parser.

The [design](https://github.com/lang198x/lang198x/blob/main/docs/plans/blitz-front-end.md)
says what will be built, in which order, and what is left out.

Status: early. It reads expressions, declarations, blocks, labels and procedures. It cannot
yet read commands such as `NPrint`, or assembly, so it cannot say that a whole program is
right.

## What it does

- `lex` splits a program into words, names, numbers, strings and symbols, and keeps every
  byte.
- `parse` builds a [syntax tree](https://github.com/lang198x/syntax) and says what is
  wrong. It reads expressions, assignments, variables, constants, `DEFTYPE`, `Dim`,
  `NEWTYPE`, blocks, labels, jumps, procedures, macros and conditional compiling. `ast` has
  a typed view of each.
- `parse` also checks the program as a whole: that each block has both its ends, that each
  label is there once, and that a procedure comes before its calls and gets the right
  values.
- `Profile::word` looks up a word. It knows all 4,652 that AmiBlitz 3.15.0 has with the
  libraries that are installed with it, and says which library each comes from.

AmiBlitz 3's words depend on capital letters: `Print` is a command and `print` is a name.
A digit next to a word hides it, so AmiBlitz 3 does not see the `LSL` in `1LSL 7`.

`parse` sorts what it finds into three kinds:

| Kind | Meaning |
|---|---|
| Invalid | AmiBlitz 3 refuses it |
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
- **`Then` is optional.** `If a=1 b=2` works.
- **`Goto` cannot use a local label** such as `'loop`. Only assembly can.

## What `parse` leaves alone

- **Macros are not expanded, and other files are not opened.** If either could hold what is
  missing, `parse` says "unknown".
- **Both parts of a `CNIF` are read.** AmiBlitz 3 ignores the part that it leaves out, so it
  accepts mistakes there that `parse` reports.
- **Options are not known.** AmiBlitz 3 can require each variable to be declared, and can let
  a jump leave a procedure. The program does not say which options it needs.

## How it was checked

- **Against a second copy of the rules.** We wrote AmiBlitz 3's rules out again in another
  language. Both copies found the same 293,628 words in 1,103 programs.
- **Against programs that a Blitz editor had tokenised.** AmiBlitz 3 comes with 134 of
  them, with 2,337 words. We missed 501: 495 touch a digit, which the older editor
  allowed, and 6 are in comments.
- **Nothing is lost.** CI splits every text program that comes with AmiBlitz 3, and
  checks that no byte is missing.
- **Against AmiBlitz 3 itself.** We compiled and ran 649 small programs in AmiBlitz 3.15.0,
  in the Emu198x emulator. [`trials.txt`](crates/blitz/tests/trials.txt) records what
  each one did, and a test compares it with what `parse` says. It accepts 343 of the 344
  that AmiBlitz 3 accepted. The other has a mistake in a part that `CNIF` leaves out. It
  misses 57 of the 305 that AmiBlitz 3 refused.
- **Against real programs.** `parse` calls something invalid in 76 of the 1,096 programs
  that come with AmiBlitz 3. Most of those are C headers that were never fully converted.

`parse` does not check whether a name, a type or an array exists, how many values a
function takes, or whether a number is too big.

## Licence

GPL-2.0-or-later. See [`LICENSE`](LICENSE).

The table of words is made from [AmiBlitz 3](https://github.com/AmiBlitz/AmiBlitz3), which
is also GPL-2.0-or-later, by [`scripts/amiblitz-words.py`](scripts/amiblitz-words.py).
