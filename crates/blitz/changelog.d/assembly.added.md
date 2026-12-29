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
