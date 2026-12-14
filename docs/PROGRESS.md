# Progress

One row per milestone or search feature (decision D23), so progress is visible over time.

| Version / change | Date | Speed (nodes/s, `bench`) | Strength (Elo vs previous) | Release binary | Peak memory | Notes |
|---|---|---|---|---|---|---|
| `v0.1.0` hand-written engine | 2026-12-14 | 0 | 0 | 432 KB (352 KB stripped) | 2.0 MB | No search yet. Memory measured while running the demo in `main.rs`, since there is no `bench`. |
| M1: restructure (no behaviour change) | 2026-12-14 | 0 | 0 | 432 KB (352 KB stripped) | 2.0 MB | Code moved into `types`, `position` and `movegen`; `Bitboard` newtype. Same demo output and sizes as `v0.1.0`, so the newtype costs nothing. Memory measured on the demo, as above. |
| M2: correct position | 2026-12-14 | 0 | 0 | 391 KB (320 KB stripped) | 2.0 MB | Castling rights as flag bits, en passant as `Option<Square>`, `u16` full-move counter, no parsing panics, Zobrist keys from one compile-time stream, `Position::to_fen`, display from White's side. The binary is smaller because `rand` and `once_cell` were removed. Memory measured on the demo, as above. |

## How each column is measured

- **Speed:** `bench` (roadmap M5) searches a fixed set of positions to a fixed
  depth and reports nodes per second. The total node count is noted too: it
  only changes when search behaviour changes.
- **Strength:** a fastchess match of the new build against the previous row's
  build, for example 100–200 games at 10 s + 0.1 s from a small opening book.
  Reported as Elo ± error margin.
- **Release binary:** size of `target/release/drochess` from `cargo build --release`,
  as built and after `strip`.
- **Peak memory:** maximum resident set size (RSS) of the engine process, read
  from the operating system when it exits (`wait4` / `ru_maxrss`), during `bench`
  once it exists. Don't measure through a Python wrapper: that reports Python's
  own memory, about 12 MB.

## Why the binary and memory numbers are what they are

- **Baseline:** an empty Rust program built with the same release profile is
  368 KB (299 KB stripped) and peaks at 2.0 MB. Almost all of that is Rust's
  standard library (formatting, panics, I/O), which is linked into every
  binary, plus the dynamically loaded C library.
- **Binary size:** our own code is the difference from that baseline, about
  23 KB at M2. The drop from 432 KB at M1 comes from removing `rand` and
  `once_cell`: the Zobrist keys are now computed at compile time and stored
  as about 6 KB of constant data.
- **Peak memory:** 2.0 MB is the process baseline (the loaded program, the C
  library and the stack). A `Position` is under 150 bytes, and there is no
  search or transposition table yet, so the engine itself adds nothing
  measurable. Expect this to grow at M6, when a search runs, and later with
  a transposition table, whose size is set as an option.
- **Speed:** still 0, because there is no `bench` until M5. What we expect
  to matter once it runs, in rough order:
  - copy-make (D12): a `Position` is about 130 bytes, so copying it per move
    is cheap, but make/unmake in place could replace it if profiling says so
  - slider attacks by ray-walking (D14), which magic bitboards or PEXT would
    replace
  - a `Vec` allocated for every move list (D15), which a fixed-size list
    would replace
  - recomputing the Zobrist hash from scratch, which M3 replaces with an
    incremental update

## Machine

Numbers are only comparable when measured on the same machine. The rows above:
Linux x86_64 cloud container, rustc 1.97.0, the release profile from `Cargo.toml`.
