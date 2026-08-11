# test programs

These are `.macc` source files compiled by `build.yml` during CI to verify the
full lex/parse/codegen/link pipeline produces valid Mach-O binaries.

| file | what it tests |
|---|---|
| `hello.macc` | extern calls, string literals, minimal main |
| `fibonacci.macc` | recursion, while loop, printf with args |
| `arithmetic.macc` | all arithmetic/bitwise operators, compound assignment, ternary, sizeof, literals |
| `loops.macc` | while, for, do/while, loop+break, continue, nested loops, switch |
| `structs.macc` | struct declarations, type aliases, global variables, multi-arg functions |
| `strings.macc` | escape sequences, char literals, null pointers, libc strlen |
| `pointers.macc` | address-of, dereference, pointer args, sizeof pointer |
| `invalid.macc` | intentionally broken source -- used to verify the compiler rejects bad input |

The output binaries (`.out` files) are macOS Mach-O executables. They will not
run on Windows. Copy them to a macOS machine to execute.
