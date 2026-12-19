# Drochess user guide

How to build Drochess, play against it, and use its commands. For how it works
inside, see [ARCHITECTURE.md](ARCHITECTURE.md); for the code, the
[API docs](https://tymdrogin.github.io/drochess/drochess/).

1. [Downloading or building](#1-downloading-or-building)
2. [Running it](#2-running-it)
3. [Using it in a chess GUI](#3-using-it-in-a-chess-gui)
4. [UCI commands](#4-uci-commands)
5. [Console commands](#5-console-commands)
6. [Options](#6-options)

## 1. Downloading or building

### Download for Windows

No Rust needed: GitHub builds a ready-to-run `drochess.exe` for you. It needs
a 64-bit PC from about 2008 or later (see [CPU requirement](#cpu-requirement)).

- **A release:** open the [Releases](https://github.com/TymDrogin/drochess/releases)
  page and download `drochess.exe` from the release's files (releases after v0.4.0).
- **The latest code:** open the
  [Build runs on `dev`](https://github.com/TymDrogin/drochess/actions/workflows/build.yml?query=branch%3Adev),
  click the newest green run and download **drochess-windows** under
  "Artifacts" (you must be signed in to GitHub). It is a zip holding
  `drochess.exe`; such downloads are kept for 90 days.

Windows may warn that the file comes from an unknown publisher, because it is
not signed; choose "More info", then "Run anyway". Double-clicking it opens
the console described in section 2; GUIs and lichess-bot start it themselves.

### Build it yourself

You need **Rust** and **git**. The project pins its Rust version (1.100.1)
in `rust-toolchain.toml`: rustup installs that version by itself the first
time you run `cargo` in the project folder, so there is nothing to choose.

- **Windows:** download and run `rustup-init.exe` from <https://rustup.rs>,
  keeping the defaults. It asks to install the Visual Studio C++ build tools
  if they are missing; say yes. Git is at <https://git-scm.com>.
- **macOS and Linux:** run
  `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`.

Open a new terminal afterwards, so it finds `cargo`. Then:

```sh
git clone https://github.com/TymDrogin/drochess
cd drochess
cargo build --release
```

The engine is now at `target/release/drochess` (`drochess.exe` on Windows).
Always use the `--release` build to play: the debug build is many times
slower, because it skips optimisation and runs extra self-checks.

### CPU requirement

On x86-64 PCs (Intel and AMD), every build, yours and the downloadable
`drochess.exe`, needs a CPU with the POPCNT instruction, which counts the
pieces on a bitboard in one step: Intel from 2008 (Nehalem, the first Core i7)
and AMD from 2007 (K10, the first Phenom) or later, so nearly any PC still in
use (decision D33). On an older CPU the program crashes with an "illegal
instruction" error. The setting is in `.cargo/config.toml`; other
processors, such as ARM Macs, are not affected.

If you set the `RUSTFLAGS` environment variable yourself, it replaces that
setting, so add `+popcnt` to it, as in the PEXT command below.

Other useful commands:

| Command | What it does |
|---|---|
| `cargo test` | Runs the tests (takes a few seconds) |
| `cargo test --release -- --ignored` | Runs the slow tests (deep perft and `bench` node counts), about a minute; CI runs them too |
| `cargo doc --open` | Builds the API docs and opens them in a browser |
| `cargo run --release -- bench` | Runs the speed test and exits |
| `cargo run --release -- perft 5` | Counts moves from the start position and exits |

### Building with PEXT

The standard build looks up bishop, rook and queen moves with "magic
bitboards", which work on any PC that runs Drochess. There is an optional build that uses
the `pext` instruction instead, which CPUs from about 2013 on have (Intel
Haswell and later, AMD Excavator and later; on AMD before Zen 3 it is slow).
It plays exactly the same moves; it is there to compare speed. Build it with
the `pext` feature and BMI2 switched on for the whole program:

```sh
RUSTFLAGS="-C target-feature=+bmi2,+popcnt" cargo build --release --features pext
```

(In Windows PowerShell: `$env:RUSTFLAGS="-C target-feature=+bmi2,+popcnt"`
first, then the `cargo build` line.) `+popcnt` is there because `RUSTFLAGS`
replaces the POPCNT setting of `.cargo/config.toml` (every CPU with BMI2 has
POPCNT). `-C target-cpu=native` instead of
`-C target-feature=+bmi2,+popcnt` works too, but then the binary only runs on CPUs
like yours. Without either flag the build stops with an error that says so.
A PEXT build started on a CPU without BMI2 prints a message and exits. To run
its tests, set `RUSTDOCFLAGS` to the same value as well, since the code
examples in the docs are compiled by `rustdoc`, which ignores `RUSTFLAGS`.

## 2. Running it

```sh
cargo run --release
```

or run the binary directly. Drochess prints nothing and waits for commands,
one per line, as UCI engines do. Type `uci` to check it's alive, and `quit`
to leave. Unknown lines are ignored, as the UCI protocol requires.

On the command line, the engine also takes one of two words and exits when
it is done:

| Command line | What it does |
|---|---|
| `drochess` | Waits for commands, as described here |
| `drochess bench [depth]` | Runs the speed test ([`bench`](#bench-depth-speed-test)) and exits |
| `drochess perft <depth>` | Counts moves from the start position ([`perft`](#perft-n-or-go-perft-n-count-moves)) and exits |

Anything else, or `perft` without a valid depth, prints a short usage message
and exits with an error instead of waiting for commands.

A quick look:

```text
position startpos moves e2e4
go
info depth 1 score cp 0 nodes 20 time 0 nps 2418964 pv a7a6
info depth 2 score cp 0 nodes 599 time 0 nps 3237680 pv b7b6 a2a3
info depth 3 score cp 0 nodes 2339 time 1 nps 1231476 pv a7a6 a2a3 a6a5
info depth 4 score cp -100 nodes 51077 time 7 nps 6583904 pv a7a6 b2b4 a6a5 b4a5
info depth 5 score cp 100 nodes 377137 time 29 nps 12887009 pv b7b6 f1c4 c8b7 a2a3 b7e4
info depth 6 score cp -100 nodes 1516372 time 75 nps 20087663 pv d7d6 f1c4 a7a6 a2a3 a6a5 c4f7
bestmove d7d6
```

To play a game against it in the terminal, type `play` (see
[section 5](#5-console-commands)).

## 3. Using it in a chess GUI

Drochess speaks **UCI**, the protocol nearly every chess program uses, so any
UCI GUI can run it. Free ones include
[Cute Chess](https://cutechess.com/),
[Arena](http://www.playwitharena.de/) (Windows),
[En Croissant](https://encroissant.org/) and
[BanksiaGUI](https://banksiagui.com/).

In the GUI, add a new UCI engine and point it at
`target/release/drochess` (or `drochess.exe`). The GUI then shows the options
from [section 6](#6-options) and lets you play against the engine or run
engine matches.

**Time controls:** Drochess doesn't manage its clock yet. Whatever time
control the GUI sets, it searches 6 half-moves deep and answers, which takes
about 0.1 s per move on average (release build). Time management is planned next (see the
[roadmap](ROADMAP.md#improving-the-engine-next)).

## 4. UCI commands

These are the standard commands a GUI sends. Drochess supports:

| Command | What Drochess does |
|---|---|
| `uci` | Prints its name, author and options, then `uciok` |
| `isready` | Prints `readyok`, at once even during a search |
| `ucinewgame` | Starts a new game: back to the starting position, and the previous game's positions are forgotten (they matter for repetitions) |
| `position startpos [moves …]` | Sets the starting position, then plays the moves, written like `e2e4`, `e1g1` (castling) or `e7e8q` (promotion) |
| `position fen <fen> [moves …]` | The same, from a FEN string |
| `setoption name <name> value <value>` | Changes an option (section 6) |
| `go [depth N] [nodes N] [movetime MS] [infinite] [wtime MS btime MS winc MS binc MS movestogo N]` | Searches and prints `bestmove`. `depth`: `N` half-moves deep; `nodes`: stop after `N` positions; `movetime`: stop after `MS` milliseconds. Any order; with several, the first limit reached stops it. With none, depth 6; with `nodes` or `movetime` but no `depth`, as deep as the limit allows. `infinite`: search until `stop`, and print `bestmove` only then, even if the search ends sooner. The search runs on its own thread: `isready`, `stop` and `quit` are answered during it, and every other command waits for it to end (or, after `go infinite`, stops it first). The clock (`wtime`/`btime`: each side's time left; `winc`/`binc`: increments; `movestogo`: moves to the next time control) gives a time budget: the side to move's time, less `Move Overhead`, shared over `movestogo` moves (30 if not given), plus three quarters of the increment. Once that has passed, no new depth starts; at three times that, but never more than a quarter of the time left, the search stops at once. `infinite` ignores the clock |
| `stop` | Stops the search; it prints `bestmove` from the last depth it finished. Without a search, does nothing |
| `quit` | Exits |

It searches 1 half-move deep, then 2, and so on up to `N` (iterative
deepening), and prints one `info` line after each depth, then `bestmove`.
When `nodes` or `movetime` stops it in the middle of a depth, that depth is
thrown away: the move and score come from the last depth it finished, and
if it stopped before finishing depth 1 it still plays a legal move:

```text
info depth 5 score cp 100 nodes 377137 time 29 nps 12887009 pv b7b6 f1c4 c8b7 a2a3 b7e4
info depth 6 score cp -100 nodes 1516372 time 75 nps 20087663 pv d7d6 f1c4 a7a6 a2a3 a6a5 c4f7
```

| Field | Meaning |
|---|---|
| `depth` | Half-moves searched |
| `score cp` | Evaluation in centipawns (100 = one pawn) for the side to move; `score mate N` means mate in N moves (negative: being mated) |
| `nodes` | Positions visited since `go`, all depths so far together |
| `time` | Milliseconds since `go` |
| `nps` | Nodes per second |
| `pv` | The line it expects both sides to play, starting with its move; in the last line, the move it plays |

Problems are reported as `info string …` lines, such as
`info string Illegal move: e2e5` or `info string No such option: Hash`. An
illegal move or a bad FEN leaves the position as it was.

## 5. Console commands

Extra commands for people rather than GUIs, in the style of Stockfish.

### `d`: show the board

```text
position startpos moves e2e4 e7e5
d
 +---+---+---+---+---+---+---+---+
 | r | n | b | q | k | b | n | r | 8
 +---+---+---+---+---+---+---+---+
 | p | p | p | p |   | p | p | p | 7
 …
 | R | N | B | Q | K | B | N | R | 1
 +---+---+---+---+---+---+---+---+
   a   b   c   d   e   f   g   h

White castling rights: Kingside and Queenside
Black castling rights: Kingside and Queenside
Half move clock: 0
Full move counter: 2
Side to move: White

Fen: rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2
Key: 11DCFBB74711D25D
Checkers:
```

Upper case is White, lower case is Black. `Key` is the position's Zobrist
hash, and `Checkers` lists the pieces giving check, if any.

### `perft N` (or `go perft N`): count moves

Counts every position reachable in `N` half-moves, split by first move, as
Stockfish's `go perft` does. It's the standard test of move generation: the
totals for well-known positions are published, and comparing the per-move
lines with another engine finds the move where they differ.

```text
position startpos
perft 4
a2a3: 8457
…
g1h3: 8881

Nodes searched: 197281
Time: 6 ms (32880166 nodes per second)
```

`drochess perft N` on the command line prints the same for the start
position and exits. Depth 6 takes a few seconds; each extra half-move takes
about 30 times longer (depth 7 counts 3,195,901,860 positions).

### `bench [depth]`: speed test

Searches 49 standard test positions (Stockfish's list) at depth 6, or the
depth given, and prints:

```text
===========================
Total time (ms) : 4628
Nodes searched  : 96431076
Nodes/second    : 20832279
```

The node count is the same on every computer, so it shows whether a change
altered the search; the time measures speed. `drochess bench [depth]`
on the command line does the same and exits. The console's `bench` uses the
current options, so `setoption name Hash value 0` then `bench` shows the
search without the transposition table (434,468,735 nodes). `bench` uses a
table of its own and empties it before each position, so the count doesn't
depend on what was searched before.

### `play [white|black]`: play in the terminal

Starts a game from the current position with you on the given side (White if
left out). Type your moves like `e2e4`; the engine answers and shows the
board after each move:

```text
play
…board…
Your move:
e2e4
Engine plays c7c5
…board…
Your move:
```

An illegal move gets `Illegal move: e2e5. Your move:`. The game ends with
checkmate, stalemate, threefold repetition or the 50-move rule, and says so.
UCI commands still work during a game, so `d` shows the board and `quit`
exits.

## 6. Options

Set with `setoption name <name> value <value>`; a GUI shows them in the
engine's settings.

| Option | Type | Default | What it does |
|---|---|---|---|
| `Seed` | number, 0 to 2147483647 | 0 | When several moves are equally good, Drochess picks one at random, so games vary. A seed other than 0 makes those choices repeatable: the same seed and moves give the same game. 0 means a new random seed each run. |
| `AlphaBeta` | true/false | true | Alpha-beta pruning in the search. Off gives the same moves and scores but visits many more positions; it is there to compare the two. |
| `Quiescence` | true/false | true | At the end of each line it looks at, the engine plays out the captures until the position is quiet, so it doesn't count material that would be won back at once. Off scores a position as soon as the search depth is reached, even in the middle of an exchange; it is there to compare the two. |
| `PieceSquareTables` | true/false | true | Besides counting material, the engine gives each piece a bonus or penalty for the square it stands on: knights and bishops like the centre, pawns like to advance, the king likes to stay in the corner while there are many pieces and to come out into the centre in the endgame. Off counts material only, so every move of a piece looks equal; it is there to compare the two. |
| `Hash` | number, 0 to 1024 | 16 | The size of the transposition table in megabytes: the engine's memory of positions it has already searched, so it doesn't search them again. Bigger remembers more; 0 turns the table off (the search is then exactly as without one). Changing it empties the table. |
| `Clear Hash` | button | – | Empties the transposition table now. `ucinewgame` (a new game in a GUI) does the same. |
| `KeepHash` | true/false | true | Whether the table is kept from one move to the next. On, what the engine learned while thinking about one move helps with the next. Off, it is emptied before every move, so each move is thought about from scratch. |
| `Move Overhead` | 0 to 5000 | 50 | Milliseconds kept back from the clock for each move, for the time the move takes to reach the GUI or server. Raise it if the engine loses on time online. |
| `RandomTies` | true/false | true | What to play when several moves are equally good. On: one of them at random (see `Seed`), so games vary. Off: always the first of them in the engine's own move order, so the same position always gets the same move. |

Example:

```text
setoption name Seed value 7
setoption name AlphaBeta value false
setoption name Hash value 64
setoption name Clear Hash
```

`Clear Hash` is a button, so it has no `value`.
