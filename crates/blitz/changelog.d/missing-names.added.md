- **Missing arrays and types.** `parse` now reports an array or a type that is used before
  it is made, a procedure that uses an array without `SHARED`, and a type that is made
  twice. If another file, a macro or a library could supply the name, it says "unknown"
  ([#15](https://github.com/lang198x/blitz/pull/15)).
- **A lookup for editors.** `value_at` says which command and which value a place in the
  text is in, and what that value must be. It works on a line that is only half typed
  ([#15](https://github.com/lang198x/blitz/pull/15)).
