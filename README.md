<div align="center">

<pre>
█████╗ ██████╗ ██╗   ██╗███████╗██████╗
██╔══██╗██╔══██╗██║   ██║██╔════╝██╔══██╗
███████║██████╔╝██║   ██║█████╗  ██████╔╝
██╔══██║██╔══██╗██║   ██║██╔═══╝ ██╔══██╗
██║  ██║██║  ██║╚██████╔╝███████╗██║  ██║
╚═╝  ╚═╝╚═╝  ╚═╝ ╚═════╝ ╚══════╝╚═╝  ╚═╝
</pre>

<h1>AURA</h1>

</div>

<p align="center">
<a href="https://img.shields.io/badge/License-Apache--2.0-blue.svg"><img src="https://img.shields.io/badge/License-Apache--2.0-blue.svg" alt="License: Apache-2.0"></a>
<a href="https://img.shields.io/badge/Rust-1.78%2B-orange.svg"><img src="https://img.shields.io/badge/Rust-1.78%2B-orange.svg" alt="Rust: 1.78+"></a>
<a href="https://img.shields.io/badge/Platforms-Windows%20|%20Linux%20|%20macOS%20|%20iOS-lightgrey.svg"><img src="https://img.shields.io/badge/Platforms-Windows%20|%20Linux%20|%20macOS%20|%20iOS-lightgrey.svg" alt="Platforms: Windows | Linux | macOS | iOS"></a>
<a href="https://img.shields.io/badge/Build-passing-brightgreen.svg"><img src="https://img.shields.io/badge/Build-passing-brightgreen.svg" alt="Build: passing"></a>
<a href="https://img.shields.io/badge/Version-0.1.0--alpha-purple.svg"><img src="https://img.shields.io/badge/Version-0.1.0--alpha-purple.svg" alt="Version: 0.1.0-alpha"></a>
</p>

<blockquote align="center">
<em>Minimalist human syntax, raw native execution.</em>
</blockquote>

---

## Philosophy

Aura is born from a simple conviction: programming languages should be readable by humans first, machines second. Every design decision follows from this principle.

**Readability over cleverness.** Aura favors explicit, verbose constructs over terse symbols. Where other languages use sigils and implicit behavior, Aura uses keywords and visible structure. The code reads like a specification.

**Explicitness over magic.** No hidden allocations, no implicit conversions, no runtime surprises. If memory is allocated, you see it. If a function is called, you see it. The mental model matches the machine model.

**Native binaries over VMs.** Aura compiles ahead-of-time to C23, then to machine code. No interpreter, no bytecode, no JIT, no garbage collector. The output is a standalone executable that runs at the speed of C with the safety of a modern type system.

**Deterministic memory over GC.** Ownership is explicit. Lifetimes are visible. The compiler enforces rules at compile time; the runtime enforces nothing. Memory management is a compile-time concern, not a runtime service.

**Cross-platform by default.** The same source builds on Windows, Linux, macOS, and iOS without modification. The C23 backend targets the system compiler, inheriting its platform support.

---

## Features

- **Primitive types:** `Int` (signed 64-bit), `String` (UTF-8, heap-allocated), `Bool`, `Void`
- **Variables:** `let` bindings with optional type annotations, type inference
- **Functions:** `fn` declarations with parameters, return types, and expression bodies
- **Control flow:** `if` / `else`, `while` loops, `for` loops with init/condition/post
- **Output:** `print` statement for any printable type
- **Arithmetic:** `+`, `-`, `*`, `/`, `%` on integers
- **String concatenation:** `+` operator on strings
- **Comparisons:** `==`, `!=`, `<`, `<=`, `>`, `>=`
- **Logical operators:** `&&`, `||`, `!`
- **Function calls:** positional arguments, recursive calls supported
- **Comments:** `#` line comments, `#* ... *#` nestable block comments

---

## Architecture

```
.aura source → aura_lexer → aura_parser → aura_analyzer → aura_codegen → C23 → system C compiler → native binary
```

```mermaid
flowchart LR
    A[.aura source] --> B[aura_lexer]
    B --> C[aura_parser]
    C --> D[aura_analyzer]
    D --> E[aura_codegen]
    E --> F[C23 source]
    F --> G[system C compiler]
    G --> H[native binary]
```

---

## Installation

```bash
git clone https://github.com/ale-ratalife/Aura
cd Aura
cargo build --release --workspace
```

Add the resulting binary to your PATH:

- **Windows:** `C:\Users\telle\OneDrive\Desktop\Aura\target\release\aura.exe`
- **Linux/macOS:** `~/Aura/target/release/aura`

---

## CLI Usage

```bash
# Run a file directly (compile + execute)
aura run examples/demo.aura

# Build to an executable
aura build examples/demo.aura

# Build for a specific target (cross-compilation)
aura build examples/demo.aura --target x86_64-unknown-linux-gnu

# Type-check only (no codegen)
aura check examples/demo.aura

# Emit generated C23 source to stdout
aura emit-c examples/demo.aura

# Show version
aura --version

# Show help
aura --help
```

---

## Cross-Compilation

| Target | Toolchain Setup |
|--------|-----------------|
| `x86_64-pc-windows-msvc` | `rustup target add x86_64-pc-windows-msvc` — ensure `link.exe` on PATH (Visual Studio Build Tools) |
| `x86_64-pc-windows-gnu` | `rustup target add x86_64-pc-windows-gnu` — ensure `gcc.exe` on PATH (MinGW-w64) |
| `x86_64-unknown-linux-gnu` | `rustup target add x86_64-unknown-linux-gnu` — install `clang` or `gcc` |
| `aarch64-apple-darwin` | `rustup target add aarch64-apple-darwin` — requires Xcode Command Line Tools |
| `aarch64-apple-ios` | `rustup target add aarch64-apple-ios` — requires `xcodebuild` + code signing identity |

The compiler prefers `zig cc` for cross-compilation, then `clang`, then `gcc`. All three are probed automatically.

---

## Language Tour

```aura
# This is a line comment
#* This is a nestable block comment
   #* Nested block comment *#
 *#

fn factorial(n: Int) -> Int {
    if n <= 1 {
        1
    } else {
        n * factorial(n - 1)
    }
}

fn fib(n: Int) -> Int {
    if n <= 1 {
        n
    } else {
        fib(n - 1) + fib(n - 2)
    }
}

fn main() {
    let greeting = "Hello" + ", " + "Aura!"
    print(greeting)

    let x = 42
    if x == 42 {
        print("The answer!")
    } else {
        print("Not the answer.")
    }

    let i = 0
    while i < 3 {
        print("Loading" + ".".repeat(i + 1))
        sleep_ms(200)
        i = i + 1
    }

    for j in 1..=10 {
        print("Step " + j.to_string())
    }

    print("factorial(5) = " + factorial(5).to_string())
    print("fib(10) = " + fib(10).to_string())
}
```

---

## Project Layout

```
Aura/
├── .gitignore
├── Cargo.toml
├── LICENSE
├── README.md
├── rust-toolchain.toml
├── crates/
│   ├── aura_ast/
│   │   ├── Cargo.toml
│   │   └── src/lib.rs
│   ├── aura_lexer/
│   │   ├── Cargo.toml
│   │   └── src/lib.rs
│   ├── aura_parser/
│   │   ├── Cargo.toml
│   │   └── src/lib.rs
│   ├── aura_analyzer/
│   │   ├── Cargo.toml
│   │   └── src/lib.rs
│   ├── aura_codegen/
│   │   ├── Cargo.toml
│   │   └── src/lib.rs
│   └── aura_cli/
│       ├── Cargo.toml
│       └── src/main.rs
├── runtime/
│   ├── aura_runtime.h
│   └── aura_runtime.c
├── stdlib/
│   └── core.aura
└── examples/
    └── demo.aura
```

---

## Roadmap

- Module system with `import` declarations
- Generic types and traits
- Foreign Function Interface (FFI) to C libraries
- Package manager: `aura_pkg`
- Language Server Protocol (LSP) implementation
- WebAssembly backend via `wasm32-wasip1` target
- Incremental compilation and caching
- Debug information (DWARF/PDB) emission

---

## Contributing

See `CONTRIBUTING.md` for guidelines.

---

## License

Apache-2.0 © 2026 Alejandro Téllez (ale-ratalife)