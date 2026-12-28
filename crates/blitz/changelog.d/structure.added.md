- **Reads blocks, labels, jumps, procedures, macros and conditional compiling.** `parse` also
  checks that each block has both its ends, that each label is there once, and that a
  procedure comes before its calls and gets the right values. If a macro or another file
  could hold what is missing, it says "unknown". The rules were tried in AmiBlitz 3.15.0.
