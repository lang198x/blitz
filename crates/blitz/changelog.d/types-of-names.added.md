- **Types that do not match.** `parse` now reports a variable or an array that is used with
  another type, such as `a.l=2` after `a.w=1`
  ([#17](https://github.com/lang198x/blitz/pull/17)).
- **Items that a type does not have**, such as `ship\speed` when `NEWTYPE .ship` has no
  `speed`. It follows types inside types, and pointers
  ([#17](https://github.com/lang198x/blitz/pull/17)).
- **The wrong number of sizes**, such as `a(1,2)` after `Dim a(3)`
  ([#17](https://github.com/lang198x/blitz/pull/17)).
