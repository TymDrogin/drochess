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

Release `v0.7.2` is a tooling release: CI now also runs the slow tests
(deep perft and the `bench` node counts) on every change, and the project
builds with a pinned Rust 1.100.1 (edition 2024). It plays exactly like
`v0.7.1`.

`v0.7.1` ("on the clock") brought two things. **Piece-square
tables** teach the engine where pieces belong (knights in the centre, the
king tucked away until the endgame). And **proper UCI play**: the search
runs on its own thread, so `stop` and `isready` answer while it thinks,
`go infinite` analyses until `stop`, and with a clock (`wtime`, `btime`,
`winc`, `binc`, `movestogo`) it budgets its time per move. At 10 seconds +
0.1 per move it beat `v0.7.0` **198 to 1, with 1 draw** in 200 games, too
lopsided for a precise Elo figure. It speaks UCI, so it runs in any chess
GUI (Cute Chess, Arena, En Croissant) or match tool, and needs a CPU from
about 2008 or later (POPCNT).

- **Performance** (roadmap M9): magic bitboards for sliding pieces, an
  opt-in PEXT build, and a lazy legality check in the search. What was
  tried and why some ideas didn't pay off is in
  [docs/PROGRESS.md](docs/PROGRESS.md).

- **Documentation**: the [user guide](docs/USER_GUIDE.md) (building, GUIs,
  every command and option), the [architecture guide](docs/ARCHITECTURE.md)
  (how it works inside) and the [API docs](https://tymdrogin.github.io/drochess/).

- **Position**: bitboards, castling rights, en passant, Zobrist hashing, FEN in and out.
- **Move generation**: fully legal, checked with perft on the six standard
  test positions (about 40 million positions per second in `perft 6`).
  Slider attacks by magic bitboards, or PEXT in an opt-in build.
- **UCI**: `uci`, `isready`, `ucinewgame`, `position`, `go`, `stop`, `quit`,
  `setoption` (options `Seed`, `AlphaBeta`, `Hash`, `Clear Hash`, `KeepHash`, `RandomTies`, `Quiescence`, `PieceSquareTables`, `Move Overhead`).
  The search runs on its own thread, so `stop` and `isready` answer while it
  thinks, and `go infinite` searches until `stop`.
  With a clock (`wtime`, `btime`, `winc`, `binc`, `movestogo`) it budgets its
  time per move, keeping back `Move Overhead` (50 ms by default).
- **Search**: alpha-beta to a depth (`go depth N`, 6 by default), or until a
  node or time limit (`go nodes N`, `go movetime MS`),
  reached by iterative deepening with an `info` line and planned line per depth,
  material and piece-square tables (`PieceSquareTables`), checkmate,
  stalemate, repetition and the 50-move rule,
  with a 16 MB transposition table (`Hash`), captures ordered by MVV-LVA,
  and quiescence search at the leaves (`Quiescence`), about 9
  million positions per second in `bench` (depth 6).
  See [docs/demos/M6.md](docs/demos/M6.md).
- **Debug commands**: `d` (show the board), `perft N`, `bench [depth]`,
  `play [white|black]` (a console game). See [docs/demos/M4.md](docs/demos/M4.md)
  and [docs/demos/M5.md](docs/demos/M5.md) for examples.
- **Not yet**: killer moves and the history heuristic, and analysis
  features such as `MultiPV`.
  These are the next work, the
  [search milestones](docs/ROADMAP.md#search-milestones-s1-s2-) in the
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
It needs a PC from about 2008 or later (Intel from 2008, AMD from 2007), and
so does a build of your own on an Intel or AMD PC; see the
[user guide](docs/USER_GUIDE.md#cpu-requirement).

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (via rustup; the project pins Rust 1.100.1 in `rust-toolchain.toml` and rustup installs it automatically)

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
