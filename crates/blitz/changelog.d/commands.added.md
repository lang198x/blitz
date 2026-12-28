- **Commands and functions.** `parse` now reads the commands of AmiBlitz 3's libraries, such
  as `NPrint` and `InitBank`, and the compiler's own, such as `Read`, `Data` and `Free`. It
  checks how many values each one has, and which must be strings, arrays or variables.
- **`Profile::command` and `Profile::commands`.** They give each command's values, their
  types, what it gives, and AmiBlitz 3's own line of help, so an editor can offer completion
  and hints.
