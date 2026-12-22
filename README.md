# VMA - Visual Macro Assembler
<p align="center">
  <img src="assets/logo.png" alt="Visual Macro Assembler C64 banner" width="30%">
</p>
<!-- badges:start -->
<p align="center">
  <a href="https://www.c64va.pro/"><img src="https://img.shields.io/badge/website-c64va.pro-e05d44?style=flat" alt="Website"></a>
  <a href="https://github.com/zstarczali/VMA/releases/latest"><img src="https://img.shields.io/github/v/release/zstarczali/VMA?label=version&color=4c1" alt="Version"></a>
  <a href="https://github.com/zstarczali/VMA/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/zstarczali/VMA/release.yml?branch=main&label=build" alt="Build"></a>
  <a href="https://github.com/zstarczali/VMA/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License: MIT"></a>
  <a href="https://www.c64va.pro/register/donate.php"><img src="https://img.shields.io/badge/donate-PayPal-00457C?logo=paypal&logoColor=white" alt="Donate"></a>
</p>
<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-library%20%2B%20CLI-B7410E?logo=rust&logoColor=white" alt="Rust"></a>
  <a href="https://en.wikipedia.org/wiki/Commodore_64"><img src="https://img.shields.io/badge/target-C64%20%2F%206502-6c5eb5?logo=commodore&logoColor=white" alt="Target: C64 / 6502"></a>
  <a href="https://www.rust-lang.org/tools/install"><img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-555" alt="Platforms"></a>
  <a href="https://github.com/zstarczali/VMA/commits/main"><img src="https://img.shields.io/github/last-commit/zstarczali/VMA/main" alt="Last commit"></a>
  <a href="https://github.com/zstarczali/VMA/graphs/commit-activity"><img src="https://img.shields.io/github/commit-activity/m/zstarczali/VMA" alt="Commit activity"></a>
  <a href="https://github.com/zstarczali/VMA/issues"><img src="https://img.shields.io/github/issues/zstarczali/VMA" alt="Issues"></a>
  <a href="https://github.com/zstarczali/VMA/stargazers"><img src="https://img.shields.io/github/stars/zstarczali/VMA?style=flat" alt="Stars"></a>
</p>
<p align="center">
  <a href="https://github.com/zstarczali/VMA/blob/main/docs/VMA-Manual.md"><img src="https://img.shields.io/badge/manual-English-ddd" alt="Manual (English)"></a>
  <a href="https://github.com/zstarczali/VMA/blob/main/docs/VMA-Manual.hu.md"><img src="https://img.shields.io/badge/k%C3%A9zik%C3%B6nyv-Magyar-ddd" alt="Kézikönyv (magyar)"></a>
  <a href="https://www.c64va.pro/"><img src="https://img.shields.io/badge/used%20by-C64%20Visual%20Assembler-8a2be2" alt="C64 Visual Assembler"></a>
  <a href="https://github.com/zstarczali/UltimateBasic"><img src="https://img.shields.io/badge/sibling-Ultimate%20Basic-8a2be2" alt="Ultimate Basic"></a>
</p>
<!-- badges:end -->

Version 2.8.1.

2.8.1: a faster compiler, the same bytes. A small program builds in about half the time (the parser prepares only the
rules a source uses); thousands of macro calls, `.const`s built on each other or a long `.fill` with an expression
build 5–10 times faster, and `--analyze` (the app's live views) lays a program out from one parse and one macro
expansion instead of repeating them. Fixed: a character outside ASCII in a number of a `.byte` / `.word` list
(`$1é`) could crash the compiler.

2.8.0: the runtime `.if` / `.while` / `.repeat` of different `.include`d files no longer share their generated
labels; before, a program with them in more than one file could branch into the wrong one ("branch too far").

2.7.0: UPIC pictures for the C64 Ultimate / Ultimate 64 Elite-II (64 MHz): 320×200 with any of the 16 colours on
every pixel. `.upic_load "picture.upic"` puts the picture at `$2000`, `.upic_palette` sends its own colours to the
Ultimate, `.upic_init` sets up the cycle-exact display (carry set: no 64 MHz), `.upic_show` draws one frame.

2.6.2: an empty text (`.text 0, 0, ""`, `.string`, `.rawtext`, `.petscii`, `.print`) produces no bytes;
before, it silently fell back to the sample text "HELLO C64" / "HELLO" (`.petscii …, "", null` gives the `$00` alone).

2.6.1: `.turbo_check` (now 83 bytes) measures the speed with a loop that touches no I/O: with the turbo the CPU
waits for the 1 MHz bus on every I/O access, so 2.6.0, which counted `$D012` reads, never saw the turbo and
answered "no" after 5 s.

2.6.0: the `.turbo_check` directive: are the Ultimate 64 / C64 Ultimate turbo registers on, and does
the speed set in `$D031` (`.turbo_set`) really run yet — the firmware keeps the CPU at 1 MHz for about a second
after it starts a program; it waits ~5 s at most. A = 1 / Z = 0: yes, A = 0 / Z = 1: no. The `.turbo_set` speed
table of the manual is fixed (index 7 = 12 MHz, 15 = 64 MHz).

2.5.0: `vma build -v` (`--verbose`) prints a build report: the source's lines and included files, the number of
symbols, constants, macros and defines, the lines left out by conditional assembly, the BASIC stub, the entry, every
written segment with its range and size, the deferred writes and the PRG's size and load address. In the library
`BuildOptions::verbose` fills `BuildResult::log`, which the JSON answer (`--json`, the app's `vma_build`) carries
as `log`.

2.4.0: a block program is a `.vas` file (formerly `.json`): `.include "macros"` looks for `macros.vas`, and
when a `.vas` or `.json` file is not found, the same name with the other extension is tried, so older projects keep
building.

2.3.0: `--analyze FILE` writes the app's analysis (the `--json` answer plus the listing of every line, also when
the build fails): the C64 Visual Assembler has no compiler of its own any more and reads every view from it. A
local label is taken as an absolute operand too (`JMP Second.lp`, `LDA .lp+1,X`); before, it was an invalid operand.

2.2.0: `.u64_palette "file.vpl"`, `.u64_palette_color index, $RRGGBB` and `.u64_palette_reset` set the
video palette of an Ultimate 64 / C64 Ultimate through its Command Interface (firmware 3.15+).

2.1.1: a source's own BASIC SYS line at `$0801` is found when it comes after the code (as Restore64
disassemblies write it, with a label in front) and stays at `$0801`; before, it was moved over the first 12 bytes of
the code.

The 6502 / 6510 assembler of [C64 Visual Assembler](https://github.com/zstarczali/VisualAssembler), in Rust:
a library (`vma`) and a command-line compiler (`vma build`).


It assembles the VMA language — the Expert-mode text of Visual Assembler — byte for byte like the
app's JavaScript compiler: instructions (with the NMOS illegal opcodes and their aliases), labels
(local `.name`, anonymous `-` / `+`, self-modifying `label:#$00`), expressions with `*` as the
program counter, `.byte` / `.word` / `.text` / `.fill` / `.align`, `.const` / `.define` / `.if` /
`.assert`, `.var`, long branches (`LBNE` …), user macros (`.macro` … `.endm`, Kick-style `{ }`), and
every library macro of the app (TEXT, PRINT, SPRITE_*, JOYSTICK, MOUSE, MEMCPY / MEMSET, REU_*,
runtime `.if` / `.while` / `.repeat`, DELAY, INCBIN, KOALA, SID, SID_PLAYER, LEVEL, LEVEL_ROW,
INCLUDE …). A KickAssembler project reaches it through the app's Kick preprocessor, whose output is
VMA text.

## Manual

The language manual: [English](docs/VMA-Manual.md) · [Magyar](docs/VMA-Manual.hu.md) — source format, numbers and
expressions, addressing modes, the 6502 instructions, every directive and library macro, the KickAssembler-style
syntax, the command line and the known limitations.

## Command line

Ready-made `vma` binaries for Windows x64 / ARM64, macOS x64 / ARM64 and Linux x64 are on the
[Releases](https://github.com/zstarczali/VMA/releases) page, with this README and the manuals as PDF (built by
`.github/workflows/release.yml`, started by hand).
Or build it yourself:

```bash
cargo build --release
target/release/vma build game.asm -o game.prg
target/release/vma build game.asm --debug          # game.prg + .sym / .vs / .dbg
target/release/vma build game.asm --no-basic-stub  # no 10 SYS line
target/release/vma build game.asm -v               # with a build report
target/release/vma build game.asm --crt game.crt   # Magic Desk cartridge
target/release/vma build game.asm --d64 --add music.prg  # 1541 disk image, no c1541 needed
target/release/vma --help
```

Files named by `.incbin` / `.koala` / `.level` / `.u64_palette` / `.sid` / `.include` are looked up in the folder of
the input (`--base-dir`), then in every `--search` folder.

## Library

```rust
let prg = vma::build_with_files(&source, &vma::BuildOptions::default(), &vma::DirFiles { bases: vec![dir] })?;
```

The methods of `asm::Assembler` take the program it was made from (`Assembler::new(&program)`); `fresh()` gives
another assembler of the same program without expanding its macros and includes again.

`build_result` adds what the app reads besides the PRG: the debugger files, the symbols, the
laid-out lines, the written segments and the memory view; errors carry the app's translation key
(`CompileError::key` / `params`). With `BuildOptions { verbose: true, .. }` it also writes the build report
(`BuildResult::log`, the same lines as `vma build -v`).

## Tests

`cargo test` runs the unit tests, one of which checks that the parser's quick look at a line never skips a rule that
matches it. The byte-for-byte contract is checked in the Visual Assembler
repository: its golden corpus (`tests/vma-golden`, every sample, template, palette macro, opcode and
the Kick fixtures) is built by the JavaScript compiler and by this CLI (`VMA_BIN=…/vma npm test`,
`node scripts/vma-rust-report.js`).

## License

MIT — see [LICENSE](LICENSE).
