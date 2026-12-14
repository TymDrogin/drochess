# Drochess chess engine

Drochess is a chess engine I am working on in my free time.
The engine is fully implemented in Rust, and aims to be simple in design and fast.
I am trying to use most of the conventional techniques for developing an engine while
maintaining the clarity of the design and using as many nice developer features Rust has to offer as possible.

If you are interested in contributing, please do.
Every module does exactly what you would expect it to do.

The plan for finishing the engine is in [docs/ROADMAP.md](docs/ROADMAP.md), and the
design decisions behind it are in [docs/DECISIONS.md](docs/DECISIONS.md).
Release `v0.1.0` is the engine as I first wrote it by hand.

## Status

- **Game state**: bitboard board representation, castling rights, Zobrist hashing.
- **FEN processor**: parses FEN strings into a game state.
- **Display**: board and moves printed in the console.
- **Move generation**: bitboard based, work in progress (precomputed attack tables;
  castling is wired in, the other pieces are being finished).
- **Not yet**: search, evaluation, UCI. See the roadmap.

## Libraries

- **thiserror**: easy errors.
- **rand**: random numbers for the Zobrist keys.
- **once_cell**: lazily initialised statics, used for lookup tables.

## Getting started

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install)

### Installation

1. Clone the repository:
    ```sh
    git clone https://github.com/TymDrogin/drochess
    ```
2. Navigate to the project directory:
    ```sh
    cd drochess
    ```
3. Build the project:
    ```sh
    cargo build
    ```

### Running the engine

```sh
cargo run
```

### Tests

```sh
cargo test
```

Benchmarks are not yet implemented, however they are planned.

## Contributing

Every change goes through a pull request into `dev`. CI must pass: build, tests,
clippy and `cargo fmt --check`, so run `cargo fmt` before committing.
