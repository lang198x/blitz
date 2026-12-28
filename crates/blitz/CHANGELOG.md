# Changelog

All notable changes to `lang198x-blitz` are recorded here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.2](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.1...lang198x-blitz-v0.1.2) - 2026-12-28

### Added

- read AmiBlitz 3 blocks, labels, procedures and macros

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
