# lang198x-blitz

Read [PRINCIPLES.md](PRINCIPLES.md) first; [MANIFESTO.md](MANIFESTO.md) explains
why and [PRACTICE.md](PRACTICE.md) explains the shared method.

This crate is the Blitz Basic family: one parser, with a profile for each dialect.
Two records bind it:

- Lang198x's [shared syntax layer decision](https://github.com/lang198x/lang198x/blob/main/decisions/shared-syntax-layer.md):
  families, profiles, the tree, testing.
- The [design](https://github.com/lang198x/lang198x/blob/main/docs/plans/blitz-front-end.md):
  the order of work, and what is not included.

## Rules that are easy to break

- **The original software decides.** Its source tells us where to look. A rule that
  the parser relies on also needs a trial in the original, or a note that it has had
  none.
- **Profiles name the exact version they describe.** The first is AmiBlitz 3.15.0, at
  commit `43c6ed1`. A program that passes for one version is not assumed to pass for
  another.
- **Copy only from AmiBlitz 3,** which is GPL 2.0 or later, and say so where you do.
  The published sources of Blitz Basic 2 state no licence. Read them for facts, and
  copy nothing from them. bb2ascii is GPL 3.0, so do not use its tables.
- **Unknown is not an error.** A command from a library that we do not have, or a name
  that a macro or an included file may supply, is reported as unknown.
- **Do not impose AMOS on Blitz.** They share `lang198x-syntax` and nothing else.
- **Never commit tokenised programs.** `.bb` and `.bb2` files are used only for private
  checks.
- **Parsing never fails and no input panics.**
- **Documentation is plain English,** and every public item is documented.

## Working here

- Rust is pinned in `rust-toolchain.toml`. In sessions that set `RUSTUP_TOOLCHAIN`, run
  cargo with `env -u RUSTUP_TOOLCHAIN` so the pin applies.
- Before pushing: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo llvm-cov --workspace`. CI fails below 95% line coverage.
- Land work through pull requests, rebase-merged. Every commit subject and PR title is a
  conventional commit. A pull request that releases adds a fragment to
  `crates/blitz/changelog.d/`.
