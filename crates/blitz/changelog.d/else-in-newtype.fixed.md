- `parse` no longer runs for ever on a program with `Else` inside a `NEWTYPE`, or with a
  macro call after `Else`, as in `Else !draw`.
