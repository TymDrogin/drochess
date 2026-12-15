# Drochess chess engine

Drochess is a chess engine I am working on in my free time.
The engine is fully implemented in Rust, and aims to be simple in design and fast.
I am trying to use most of the conventional techniques for developing an engine while
maintaining the clarity of the design and using as many nice developer features Rust has to offer as possible.

If you are interested in contributing, please do.
Every module does exactly what you would expect it to do.

The plan for the engine is in [docs/ROADMAP.md](docs/ROADMAP.md), and the
design decisions behind it are in [docs/DECISIONS.md](docs/DECISIONS.md).
How the engine works inside is explained in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
Release `v0.1.0` is the engine as I first wrote it by hand.

The API documentation is online at <https://tymdrogin.github.io/drochess/>,
rebuilt after every merge into `dev`.

## Status

Release `v0.4.0` ("documented") is `v0.3.0`'s engine, fully documented. It
speaks UCI, so it runs in any chess GUI (Cute Chess, Arena) or match tool,
and it looks 4 half-moves ahead to pick its move.

- **Documentation**: the [user guide](docs/USER_GUIDE.md) (building, GUIs,
  every command and option), the [architecture guide](docs/ARCHITECTURE.md)
  (how it works inside) and the [API docs](https://tymdrogin.github.io/drochess/).

- **Position**: bitboards, castling rights, en passant, Zobrist hashing, FEN in and out.
- **Move generation**: fully legal, checked with perft on the six standard
  test positions (about 40 million positions per second).
- **UCI**: `uci`, `isready`, `ucinewgame`, `position`, `go`, `stop`, `quit`,
  `setoption` (options `Seed` and `AlphaBeta`).
- **Search**: alpha-beta to a fixed depth (`go depth N`, 4 by default),
  material evaluation, checkmate, stalemate, repetition and the 50-move rule.
  See [docs/demos/M6.md](docs/demos/M6.md).
- **Debug commands**: `d` (show the board), `perft N`, `bench [depth]`,
  `play [white|black]` (a console game). See [docs/demos/M4.md](docs/demos/M4.md)
  and [docs/demos/M5.md](docs/demos/M5.md) for examples.
- **Not yet**: time management (the clock is ignored), quiescence search,
  piece-square tables. These are the next work: see
  [improving the engine](docs/ROADMAP.md#improving-the-engine-next) in the
  roadmap. Playing on Lichess is postponed.

## Libraries

- **thiserror**: easy errors.
- **fastrand**: random numbers (choosing among equally good moves). The Zobrist keys are
  computed at compile time by the engine itself.

## Getting started

### Download (Windows)

A ready-to-run `drochess.exe` is attached to each release after v0.4.0, and
every build of `dev` offers one under "Artifacts" on its
[Build run](https://github.com/TymDrogin/drochess/actions/workflows/build.yml?query=branch%3Adev).
See the [user guide](docs/USER_GUIDE.md#1-downloading-or-building).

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
cargo run --release
```

Then type UCI commands, for example `position startpos moves e2e4`, `d`, `go`
or `play`. In a GUI, add `target/release/drochess` as a UCI engine.
The [user guide](docs/USER_GUIDE.md) explains every command and option.

### Tests

```sh
cargo test
```

Speed test: `cargo run --release -- bench`.

## Contributing

Every change goes through a pull request into `dev`. CI must pass: build, tests,
clippy and `cargo fmt --check`, so run `cargo fmt` before committing.
