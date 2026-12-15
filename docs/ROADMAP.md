# Roadmap

How the engine goes from `v0.1.0` (hand-written: partial move generation, no
search, no UCI) to "plays complete legal games in the console and in a GUI",
and then makes it stronger. The design choices behind it are in
[DECISIONS.md](DECISIONS.md); the `Dn` references point there.

**Status (2026-12-15):** M0–M7 are done, so the engine counts as done (D1).
Lichess (M8) is postponed (D3). The work now is
[improving the engine](#improving-the-engine-next).

## How we work

- Each numbered item below is **one task**: its own `task/<name>` branch and
  worktree, and one pull request into `dev`. Bigger items are split further
  when they start.
- Before a task starts, the author approves its scope. When it's done, CI must
  be green, and the author reviews and merges the pull request on GitHub.
  Only then is it checked off.
- A milestone ends with a row in `docs/PROGRESS.md` and, where marked, a
  version bump and GitHub release.

## M0: Foundations

Make the repository safe to change.

1. **CI workflow**: GitHub Actions running build, test, clippy and
   `fmt --check` on every pull request (D24).
2. **One-off `cargo fmt`**: formatting only, so later diffs stay readable.
3. **Hygiene**:
   - fix the `defaul` typo in `Cargo.toml`, or drop the unused `pext` feature
   - `.gitignore`: `/.idea`, `/.vscode`, `.claude/worktrees/`; commit `Cargo.lock`
   - rand 0.9: `gen()` becomes `random()`
   - refresh the README (dependencies, clone URL, features)
4. **`docs/PROGRESS.md`** with the `v0.1.0` baseline row: release binary
   size, plus speed and strength at 0, since it can't search yet (D23).

## M1: Restructure

Move code into the agreed layout without changing behaviour. The existing
14 tests must still pass after each step.

1. **Library-only logic**: `main.rs` becomes a thin entry point; delete the
   placeholder `engine` module and the empty files (D4, D9, D10).
2. **`types` module**: `Square`, `PieceType`, `Side` and `Move` move here;
   `Move` derives `Copy`, `Debug`, `PartialEq` and `Eq` (D5).
3. **`Bitboard` newtype** with operators, square iteration and `pop_lsb`,
   replacing the four hand-written bit loops (D8).
4. **`position` module**: rename `Gamestate` to `Position`; FEN becomes
   `Position::from_fen`; `Display` implementations move next to their types
   (D6, D7).
5. **Move the existing tests** into unit-test modules next to the code (D21).

## M2: Correct position

Fix the known bugs, each with a test that fails before the fix. The test is
committed first, so the history shows it red and then green.

1. **Castling rights**:
   - Black's rights currently read back as White's (operator precedence)
   - switch to four flag bits (WK, WQ, BK, BQ)
   - FEN accepts `-` and partial fields such as `KQ`
2. **En passant**: store it as `Option<Square>` (D13); FEN currently stores
   the rank instead of the file.
3. **Counters and parsing**:
   - full-move counter becomes `u16`
   - `Square` parsing returns `None` on bad input instead of panicking
   - move flags 6 and 7 don't panic
4. **Zobrist**:
   - independent keys (every table currently uses the same seed)
   - a single "Black to move" key
   - a test that the hash changes for every field it covers
5. **`Position::to_fen`**: round-trip tests on a set of FENs.
6. **Display**: labels and rank numbers are correct when Black is to move
   (or always print from White's side).

## M3: Correct move generation

1. **Attack functions**:
   - fix the bishop blocker mask on the south-east diagonal
   - remove the PEXT code
   - expose `rook_attacks`, `bishop_attacks` and `queen_attacks`
   - unit tests against hand-checked boards (D14)
2. **Pseudo-legal moves for all pieces**:
   - pawns: pushes, double pushes, captures, en passant, all four promotions
   - knights, bishops, rooks, queens, king
   - no panic on a board without a king
3. **`is_square_attacked` and legal castling**: not in check, not crossing an
   attacked square, rook present.
4. **`make_move` (copy-make)** with an incremental Zobrist update, checked in
   debug builds against a full recompute (D12). The en passant square is set
   only when an enemy pawn can capture onto it, as Stockfish does, so equal
   positions get equal hashes.
5. **`legal_moves` and perft**: the six standard positions; deep runs are
   `#[ignore]` (D11, D15, D22).

## M4: Talking to the world → release **v0.2.0**

1. **The input loop**:
   - UCI: `uci`, `isready`, `ucinewgame`, `position startpos|fen … moves …`,
     `go`, `stop`, `quit`
   - `setoption` mapped to `EngineConfig` (D16, D17)
2. **Debug commands**: `d`, `perft N` with a per-move breakdown, and `play`
   for a console game.
3. **A first `go`** that plays a random legal move. This also becomes the
   "random mover" used as a test opponent.
4. Test by hand in a GUI (Cute Chess or Arena), then release **v0.2.0:
   "plays legal moves"**.

## M5: Measuring

1. **`bench` command**: a fixed set of positions at a fixed depth; prints
   nodes, time and nodes per second. The node count acts as a fingerprint
   of search behaviour.
2. **Match setup**: fastchess, a small opening book, and a script that plays
   the new build against the previous one and reports the Elo difference.
3. **Measurement script**: binary size and peak memory; adds a row to
   `docs/PROGRESS.md`.

## M6: Search, one feature at a time → release **v0.3.0**

Each step is its own pull request, measured with M5's tools, with the result
recorded in `docs/PROGRESS.md` (D18).

1. Material evaluation and negamax at a fixed depth.
2. Alpha-beta pruning.
3. Draw detection: repetition from the Zobrist history, and the 50-move
   rule (D20).

The search stays at a fixed depth (`go` searches 4 half-moves, about 50 ms
a move). Changed 2026-12-14: time management, quiescence search, MVV-LVA
capture ordering and piece-square tables moved to after M8, to keep
the search simple until the engine is documented and on Lichess. Changed
2026-12-15: they are now the next work, in
[Improving the engine](#improving-the-engine-next).

**Done line (D1):** a 20-game match against itself with no illegal moves,
crashes or clock losses; it beats the random mover every game. Release
**v0.3.0**.

## M7: Documentation → release **v0.4.0**

Written once the code has settled and before the engine goes on Lichess (D29).

1. **API docs**: `///` comments on every public type and function; `cargo doc`
   builds without warnings, and the `missing_docs` lint is switched on.
2. **Architecture guide** (`docs/ARCHITECTURE.md`):
   - how the modules fit together (`types → position → movegen → search → uci`)
   - square mapping and bitboards
   - move encoding
   - move generation and the legality check
   - search and evaluation
3. **User guide**:
   - building and running
   - console commands (`d`, `perft`, `bench`, `play`)
   - UCI options
4. **Published API docs**: a GitHub Actions job builds `cargo doc` and
   publishes it to GitHub Pages on every merge to `dev`, so the
   site always matches the latest code.

## M8: Lichess (postponed)

Postponed 2026-12-15 (D3), so the work can go into improving the engine
first. When it is picked up again, the release that puts the engine on
Lichess was planned as **v1.0.0**.

0. Done: a ready-to-run Windows `drochess.exe`, built in CI for every pull
   request and attached to every published release (PR #50).
1. Set-up guide, added to the user guide: create the bot account and API
   token (done by the author), install lichess-bot, and configure it with our
   engine.
2. Play a few casual games; fix whatever turns up.

## Improving the engine (next)

The engine plays complete legal games, so the work turns to making it
stronger and faster. Each feature is measured on its own (D18): a match
against the previous build and a row in `docs/PROGRESS.md`. The scope, the
order and how the work is split into milestones and releases are agreed with
the author before it starts.

The candidates, starting with the search and evaluation features taken out of
M6 (2026-12-14), in the order D18 sets:

1. Iterative deepening with time management (`wtime`, `btime`, `winc`,
   `binc`, `movestogo`, `movetime`), trying the previous depth's best move
   first; the search on its own thread so `stop` and `isready` answer
   while it thinks.
2. Quiescence search.
3. Capture ordering by MVV-LVA.
4. Piece-square-table evaluation (D19).

## Later (not scheduled)

- Transposition table (reuses the Zobrist keys).
- Magic bitboards or PEXT slider attacks, tested against ray-walking.
- Fixed-size move list; make/unmake in place; fully legal generation.
- Tapered (PeSTO-style) evaluation as an `EvalKind` option.
- Move to Rust edition 2024 (D25).
- Further search features: killer moves, history heuristic, null-move
  pruning, late-move reductions.

## Open questions

- **When does `dev` get merged into `main`?** `main` is the default branch on
  GitHub. Proposal: merge `dev` into `main` at each release, so `main`
  always holds the latest released version.
- **Version numbers.** Released so far: v0.2.0 (plays legal moves), v0.3.0
  (searches; the done line) and v0.4.0 (documented). v1.0.0 was meant for
  Lichess, which is postponed; the releases for the improvement work are
  still to be chosen.
