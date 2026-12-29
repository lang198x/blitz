# Changelog

All notable changes to `lang198x-blitz` are recorded here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.9](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.8...lang198x-blitz-v0.1.9) - 2026-12-29

### Added

- **Assembly.** `parse` reads the 68000 assembly in a program, and checks each instruction's
  size, operands and numbers as AmiBlitz 3 and Blitz Basic 2.10 do. `ast` has views of the
  instructions, `Dc`, `Ds`, `Dcb`, `GetReg` and `PutReg`
  ([#19](https://github.com/lang198x/blitz/pull/19)).
- **Checks on values.** `parse` reports a string where a number belongs, a number that is too
  big, a constant that is not made before its use, and an item after `USEPATH` that the type
  does not have. It says "unknown" if a macro or another file could make it right
  ([#19](https://github.com/lang198x/blitz/pull/19)).
- **`name equ 5` and `name SET 5`** make a constant in AmiBlitz 3
  ([#19](https://github.com/lang198x/blitz/pull/19)).

## [0.1.8](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.7...lang198x-blitz-v0.1.8) - 2026-12-29

### Added

- **Types that do not match.** `parse` now reports a variable or an array that is used with
  another type, such as `a.l=2` after `a.w=1`
  ([#17](https://github.com/lang198x/blitz/pull/17)).
- **Items that a type does not have**, such as `ship\speed` when `NEWTYPE .ship` has no
  `speed`. It follows types inside types, and pointers
  ([#17](https://github.com/lang198x/blitz/pull/17)).
- **The wrong number of sizes**, such as `a(1,2)` after `Dim a(3)`
  ([#17](https://github.com/lang198x/blitz/pull/17)).

## [0.1.7](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.6...lang198x-blitz-v0.1.7) - 2026-12-29

### Added

- **Missing arrays and types.** `parse` now reports an array or a type that is used before
  it is made, a procedure that uses an array without `SHARED`, and a type that is made
  twice. If another file, a macro or a library could supply the name, it says "unknown"
  ([#15](https://github.com/lang198x/blitz/pull/15)).
- **A lookup for editors.** `value_at` says which command and which value a place in the
  text is in, and what that value must be. It works on a line that is only half typed
  ([#15](https://github.com/lang198x/blitz/pull/15)).

## [0.1.6](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.5...lang198x-blitz-v0.1.6) - 2026-12-29

### Added

- `SavedProgram` reads a program that Blitz Basic 2 saved. It keeps the commands that the
  file holds, and `file_offset` says where each report is in the file.

### Fixed

- The recorded trials have the right output for 41 programs with procedures in Blitz Basic
  2.10, and no longer have compiler logs in 11 records of AmiBlitz 3. No verdict changed.
- The documentation of `Profile` no longer says that Blitz Basic 2.10's grammar and commands
  are not read.

## [0.1.5](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.4...lang198x-blitz-v0.1.5) - 2026-12-28

### Added

- `parse` reads Blitz Basic 2.10 programs by that version's own rules, including the values
  that its commands take. `Profile::command` and `Profile::commands` know its commands too.

### Fixed

- `parse` no longer runs for ever on a program with `Else` inside a `NEWTYPE`, or with a
  macro call after `Else`, as in `Else !draw`.

## [0.1.4](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.3...lang198x-blitz-v0.1.4) - 2026-12-28

### Added

- **The words of Blitz Basic 2.10.** `lex` with `Profile::BLITZ_BASIC_2_10` splits a
  program as the original editor does, so `print` and the `LSL` in `1LSL10` are words. We
  compared 1,756 lines with the editor itself. `parse` does not read this version's grammar
  yet, and says so ([#9](https://github.com/lang198x/blitz/pull/9)).

## [0.1.3](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.2...lang198x-blitz-v0.1.3) - 2026-12-28

### Added

- **Commands and functions.** `parse` now reads the commands of AmiBlitz 3's libraries, such
  as `NPrint` and `InitBank`, and the compiler's own, such as `Read`, `Data` and `Free`. It
  checks how many values each one has, and which must be strings, arrays or variables.
- **`Profile::command` and `Profile::commands`.** They give each command's values, their
  types, what it gives, and AmiBlitz 3's own line of help, so an editor can offer completion
  and hints.

## [0.1.2](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.1...lang198x-blitz-v0.1.2) - 2026-12-28

### Added

- **Reads blocks, labels, jumps, procedures, macros and conditional compiling.** `parse` also
  checks that each block has both its ends, that each label is there once, and that a
  procedure comes before its calls and gets the right values. If a macro or another file
  could hold what is missing, it says "unknown". The rules were tried in AmiBlitz 3.15.0.

### Fixed

- **Names can have a question mark in them,** as in `done?`, as AmiBlitz 3 allows.

## [0.1.1](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.0...lang198x-blitz-v0.1.1) - 2026-12-28

### Added

- **Reads expressions, assignments and declarations.** `parse` builds a syntax tree in
  AmiBlitz 3's own order of arithmetic, and says what AmiBlitz 3 would refuse. `ast` has
  typed views of the tree. The rules were tried in AmiBlitz 3.15.0
  ([#3](https://github.com/lang198x/blitz/pull/3)).

### Fixed

- **Comments end at `:@`,** as they do in AmiBlitz 3. `lex` gives what follows as code, and
  gives `@@`, which joins two lines, as one symbol
  ([#3](https://github.com/lang198x/blitz/pull/3)).

## [0.1.0](https://github.com/lang198x/blitz/releases/tag/lang198x-blitz-v0.1.0) - 2026-12-28

### Added

- **Splits AmiBlitz 3 programs into words.** `lex` follows AmiBlitz 3.15.0's own rules and
  keeps every byte. `Profile::word` says whether AmiBlitz knows a word, and which of its
  libraries has it ([#1](https://github.com/lang198x/blitz/pull/1)).
