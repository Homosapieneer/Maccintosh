# maccintosh

**Mac**(cross)**c**(compiler)**intosh** -- compile MacC source code on Windows and get a native macOS binary out the other side.

[![CI](https://github.com/yourname/maccintosh/actions/workflows/ci.yml/badge.svg)](https://github.com/yourname/maccintosh/actions/workflows/ci.yml)
[![Rust 1.74+](https://img.shields.io/badge/rust-1.74%2B-orange.svg)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

---

it started because i needed to build macOS binaries from a Windows machine without renting CI minutes. so i wrote a compiler.

maccintosh takes `.macc` source files -- a statically-typed, C-like language -- and spits out real Mach-O 64-bit executables that run on macOS x86-64 (and Rosetta 2 on Apple Silicon). no macOS SDK required on the build side. no cross-toolchain. just cargo.

---

## what it does

```
source.macc  -->  [lexer]  -->  [parser]  -->  [codegen]  -->  [linker]  -->  a.out (Mach-O)
```

- **lexer** -- full UTF-8 tokenizer with hex/binary/octal literals, escape sequences, block comments
- **parser** -- recursive descent, produces a typed AST, collects multiple errors before bailing
- **codegen** -- x86-64 machine code, System V AMD64 ABI, stack-frame layout, branch patching
- **linker** -- hand-rolled Mach-O assembler: segments, sections, symbol table, string table, LC_MAIN, LC_LOAD_DYLIB (libSystem), relocations

everything is in pure Rust. no LLVM. no system assembler. no linker on the host.

---

## the language (MacC)

MacC is a small C-like language. if you can write C you can write MacC.

```c
// hello.macc

extern fn puts(s: *u8) -> i32;

pub fn main() -> void {
    puts("hello from macOS");
}
```

```c
// fib.macc

fn fib(n: i32) -> i32 {
    if n <= 1 { return n; }
    return fib(n - 1) + fib(n - 2);
}

pub fn main() -> i32 {
    return fib(10);
}
```

### types

| keyword      | meaning                          |
|-------------|----------------------------------|
| `i8..i64`   | signed integers                  |
| `u8..u64`   | unsigned integers                |
| `f32`, `f64`| IEEE floats                      |
| `bool`      | `true` / `false`                 |
| `char`      | Unicode scalar (stored as u32)   |
| `void`      | no value (function returns only) |
| `*T`        | raw pointer to T                 |
| `[T; N]`    | fixed-length array               |
| `fn(T)->T`  | function pointer                 |

### statements

`let`, `let mut`, `if`/`else`, `while`, `for`, `do`/`while`, `loop`, `break`, `continue`, `return`, `switch`/`case`/`default`

### operators

all the C ones: `+`, `-`, `*`, `/`, `%`, `&`, `|`, `^`, `~`, `<<`, `>>`, `&&`, `||`, `!`, `==`, `!=`, `<`, `<=`, `>`, `>=`, all compound assignments, ternary `? :`

### items

```c
// function definition
pub fn add(a: i32, b: i32) -> i32 { return a + b; }

// extern declaration (resolved by dyld at runtime)
extern fn printf(fmt: *u8, ...) -> i32;

// struct
struct Vec2 { x: f64, y: f64 }

// type alias
type Byte = u8;

// global variable
global mut counter: i64;
```

### literals

```c
42        // decimal int
0xFF      // hex
0b1010    // binary
0o17      // octal
1_000_000 // underscores allowed
3.14      // f64
1.5f      // f32
true / false
'a'  '\n'  '\u{1F600}'
"hello\nworld"  "\x41"
null      // null pointer
```

---

## quick start

### prerequisites

- [Rust 1.74+](https://rustup.rs)
- nothing else

### build

```sh
git clone https://github.com/yourname/maccintosh
cd maccintosh
cargo build --release
```

the binary lands at `target/release/maccintosh` (or `.exe` on Windows).

### compile something

```sh
# write a source file
echo 'extern fn puts(s: *u8) -> i32; fn main() -> void { puts("hi"); }' > hello.macc

# compile it -- produces a.out
./maccintosh build hello.macc

# copy a.out to your Mac and run it
scp a.out mac-machine:~/hello
ssh mac-machine chmod +x ~/hello && ~/hello
```

---

## cli reference

```
maccintosh <COMMAND>

Commands:
  build        Compile source files into a native macOS executable
  check        Parse and type-check without producing output
  dump-ast     Print the AST as JSON
  dump-tokens  Print the token stream as JSON
  clean        Remove build artifacts
  version      Print version and target info
```

### build

```
maccintosh build [OPTIONS] <FILE>...

Options:
  -o, --output <FILE>        Output path [default: a.out]
  -O, --opt <LEVEL>          Optimisation: 0, 1, 2 [default: 0]
      --no-pie               Disable position-independent executable
      --min-macos <VERSION>  Deployment target [default: 12.0]
  -v, --verbose
```

### check

```
maccintosh check <FILE>...
```

runs lex + parse + codegen. no output file is written. exits 0 if clean.

### dump-ast

```
maccintosh dump-ast [--output out.json] <FILE>
```

### dump-tokens

```
maccintosh dump-tokens [--output out.json] <FILE>
```

---

## project layout

```
maccintosh/
  Cargo.toml                   workspace root

  crates/
    maccintosh-ast/            AST node types and visitor trait
    maccintosh-lexer/          tokenizer
    maccintosh-parser/         recursive descent parser
    maccintosh-codegen/        x86-64 code generator + Mach-O object model
    maccintosh-linker/         Mach-O binary assembler
    maccintosh-core/           pipeline orchestration, diagnostics, options
    maccintosh-cli/            clap CLI driver

  .github/workflows/ci.yml     GitHub Actions CI
```

each crate has its own `src/` and `tests/` directory. the dependency graph is strictly layered -- no cycles:

```
cli -> core -> linker -> codegen -> parser -> lexer -> ast
```

---

## running the tests

```sh
# all workspace tests
cargo test --workspace

# one crate
cargo test -p maccintosh-lexer

# with output visible
cargo test --workspace -- --nocapture
```

---

## contributing

contributions are welcome. a few things worth knowing:

- run `cargo fmt --all` before committing
- `cargo clippy --workspace --all-targets -- -D warnings` should be clean
- add tests for any new language feature -- both unit tests in the crate and a case in `maccintosh-core/tests/integration.rs`
- the CI runs on push and PR against `main`

---

## architecture notes

### codegen

the code generator follows the System V AMD64 ABI. function arguments land in `rdi`, `rsi`, `rdx`, `rcx`, `r8`, `r9`. return values go in `rax`. the frame is built with a standard push-rbp / mov-rbp-rsp prologue and the frame size is back-patched after the function body is emitted.

expression results always end up in `rax`. sub-expressions are spilled to scratch registers (r10, r11, etc.) via a pool allocator. branch instructions use 32-bit PC-relative displacements that are back-patched once the target offset is known.

### linker

the linker assembles a single flat Mach-O binary in six phases:

1. merge section bytes from all object files
2. compute virtual address layout (page-aligned, TEXT base at `0x100000000`)
3. build the nlist_64 symbol table (local, external-defined, undefined)
4. apply PC-relative and absolute relocations
5. emit header + load commands (LC_SEGMENT_64 x3, LC_SYMTAB, LC_DYSYMTAB, LC_LOAD_DYLINKER, LC_LOAD_DYLIB, LC_MAIN, LC_VERSION_MIN_MACOSX)
6. append section bodies, symbol table, string table

the output is a position-independent (`MH_PIE`) executable that links against `libSystem.B.dylib` for the C runtime.

### diagnostics

every compiler phase returns its errors as a plain `Vec<SomeError>` rather than panicking. the `Diagnostics` struct in `maccintosh-core` collects them all and converts them to a unified `Diagnostic` type with file, line, column, severity, and phase label. the CLI renders these in colour using the `colored` crate.

---

## roadmap

things that would be nice to add someday:

- type checker / semantic analysis pass
- struct field access (requires type info at codegen time)
- SSE2 float operations
- multi-file compilation (already partially scaffolded)
- a proper IR between parser and codegen
- arm64 backend (for running directly on Apple Silicon without Rosetta)
- LSP server for editor support

---

## license

MIT. see [LICENSE](LICENSE).

---

*built on a Windows machine because that was all i had.*
