# lang198x-blitz

[![CI](https://github.com/lang198x/blitz/actions/workflows/ci.yml/badge.svg)](https://github.com/lang198x/blitz/actions/workflows/ci.yml)

Reads Blitz Basic source for [Lang198x](https://github.com/lang198x), for command-line
tools and editors. It starts with **AmiBlitz 3**. **Blitz Basic 2** will follow as a
second dialect of the same parser.

The [design](https://github.com/lang198x/lang198x/blob/main/docs/plans/blitz-front-end.md)
says what will be built, in which order, and what is left out.

Status: early. It can split a program into words. It cannot yet say whether a program is
right.

## What it does

- `lex` splits a program into words, names, numbers, strings and symbols, and keeps every
  byte.
- `Profile::word` looks up a word. It knows all 4,652 that AmiBlitz 3.15.0 has with the
  libraries that are installed with it, and says which library each comes from.

AmiBlitz 3's words depend on capital letters: `Print` is a command and `print` is a name.
A digit next to a word hides it, so AmiBlitz 3 does not see the `LSL` in `1LSL 7`.

## How it was checked

- **Against a second copy of the rules.** We wrote AmiBlitz 3's rules out again in another
  language. Both copies found the same 293,628 words in 1,103 programs.
- **Against programs that a Blitz editor had tokenised.** AmiBlitz 3 comes with 134 of
  them, with 2,337 words. We missed 501: 495 touch a digit, which the older editor
  allowed, and 6 are in comments.
- **Nothing is lost.** CI splits every text program that comes with AmiBlitz 3, and
  checks that no byte is missing.

The rules come from reading AmiBlitz 3's source. We have not tried them in AmiBlitz 3
itself yet.

## Licence

GPL-2.0-or-later. See [`LICENSE`](LICENSE).

The table of words is made from [AmiBlitz 3](https://github.com/AmiBlitz/AmiBlitz3), which
is also GPL-2.0-or-later, by [`scripts/amiblitz-words.py`](scripts/amiblitz-words.py).
