# Changelog

All notable changes to `lang198x-blitz` are recorded here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1](https://github.com/lang198x/blitz/compare/lang198x-blitz-v0.1.0...lang198x-blitz-v0.1.1) - 2026-12-28

### Added

- read AmiBlitz 3 expressions and declarations

## [0.1.0](https://github.com/lang198x/blitz/releases/tag/lang198x-blitz-v0.1.0) - 2026-12-28

### Added

- **Splits AmiBlitz 3 programs into words.** `lex` follows AmiBlitz 3.15.0's own rules and
  keeps every byte. `Profile::word` says whether AmiBlitz knows a word, and which of its
  libraries has it ([#1](https://github.com/lang198x/blitz/pull/1)).
