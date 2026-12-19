# Roadmap

How the engine goes from `v0.1.0` (hand-written: partial move generation, no
search, no UCI) to "plays complete legal games in the console and in a GUI",
and then makes it stronger. The design choices behind it are in
[DECISIONS.md](DECISIONS.md); the `Dn` references point there.

**Status (2026-12-19):** M0–M7 are done, so the engine counts as done (D1).
Lichess (M8) is postponed (D3). The work now is
[improving the engine](#improving-the-engine-next):
[M9: Performance](#m9-performance--release-v050) is done (release
**v0.5.0**), and the [search milestones](#search-milestones-s1-s2-) have
begun: [S1](#s1-iterative-deepening-and-a-transposition-table--release-v060)
and [S2](#s2-quiescence-search-and-mvv-lva--release-v070) are done
(releases **v0.6.0** and **v0.7.0**), and so are
[S3](#s3-piece-square-tables) (piece-square tables) and
[S4](#s4-uci-and-time-management--release-v071-with-s3) (UCI and time
management), released together as **v0.7.1**.
[T1](#t1-tests-and-tooling--release-v072) (tests and tooling) is done as
**v0.7.2**. Next is [M10](#m10-performance-round-2--release-v073)
(raw speed, round 2, **v0.7.3**), then M11 (board layout, **v0.7.4**).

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
faster (M9), then stronger. Each item is measured on its own (D18, D23):
its own pull request and its own row in `docs/PROGRESS.md`.

### M9: Performance → release **v0.5.0**

Planned with the author on 2026-12-15. The goal is speed, both of the
search (`bench`) and of move generation (`perft 6`). There is no numeric
target: the milestone adds the common optimisations, one at a time, in this
order.

- **Measured** with `scripts/measure.py` (the average of 10 runs, next to
  the previous build), plus a row in `docs/PROGRESS.md` per item.
- **Same search:** items 1–6 must not change what the engine plays. The
  perft counts and `bench`'s node count (43,653,997) stay identical, and
  each pull request shows it.
- **Limits:** no new dependencies; one build that runs on any x86-64 PC
  (changed 2026-12-16: any from about 2008, D33);
  `unsafe` only for magic bitboards and PEXT (D30).
- **Who:** each item is done in its own session, briefed by the coordinator
  session, which also reviews the pull request before the author merges it.

1. **Magic bitboards** for rook, bishop and queen attacks, with the best
   published magic numbers (not our own search). The attack tables are
   filled when the engine starts, so the binary doesn't grow by their size.
   Ray-walking stays, as the reference the tests compare against (D14).
2. **PEXT** slider attacks as an opt-in build feature, off in the official
   build and the Windows `drochess.exe` (older CPUs lack the instruction).
   Measured against magic, and both results recorded; magic stays the
   default whatever the result (D14). Starting PEXT at run time when the CPU
   has it is a possible later item.
3. **Board array (experiment):** a 64-square array next to the bitboards,
   so "which piece is on this square" is one lookup instead of a scan of 12
   bitboards. It makes a `Position` 64 bytes bigger, which every copy-make
   pays for (D12). Merged only if it is faster; otherwise the pull request
   is closed and the result recorded in `docs/PROGRESS.md`.
   **Done 2026-12-15: not merged** (PR #56). The lookup made `make_move`
   about 25% cheaper, but `Position` grew from 128 to 192 bytes, past the
   size the compiler copies inline, and the `memcpy` call on every move
   made the engine about 40% slower. Moved to "Later", to come back with
   make/unmake; the 128-byte limit is now D32.
4. **Lazy legality check:** legality is checked only when the search
   reaches a move, not for the whole list up front. The search currently plays
   every move twice, once in `legal_moves` to check that our king is safe
   and once to search it, and an alpha-beta cutoff throws away the checks of
   the moves it never reached. Instead, the search plays each pseudo-legal
   move once and skips it if our king is left in check.
5. **Fixed-size move list (stage 1 of "no allocations"):** move generation
   fills a list on the stack (room for 256 moves; a chess position has at
   most 218) instead of allocating a `Vec` in every position (D15).
   **Done 2026-12-15: not merged** (PR #60). No measurable gain: allocating
   and freeing the lists was only 1.6% of the engine's instructions (the
   allocator recycles freed blocks cheaply), and the fixed list spent about
   the same on copying and zero-filling its 520 bytes. Moved to "Later".
6. ~~**The remaining allocations (stage 2)**~~: dropped 2026-12-15. M9.5
   showed allocations cost at most 1.6%, and these smaller ones less.
7. **Transposition table** (D31): remembers positions already searched, so
   the search reaches the same depth with less work. A UCI option `Hash`
   sets its size in MB, 16 by default; 0 turns it off. It is the one item
   that changes the node count, so it is judged by time, not nodes per
   second:
   - `bench` with the table and without it (`Hash` 0) on the same build:
     total time and nodes, and per position the time saved and whether the
     best move is the same (a remembered result can come from another move
     order, so a few may differ);
   - the usual 200-game match against the previous build, which shows
     whether the moves that differ are any worse.

   **Moved 2026-12-15 to the [search milestones](#search-milestones-s1-s2-)**,
   by the author's choice: it changes what the search does, and it pays off
   most together with iterative deepening, which is a search feature too.

**Released v0.5.0 on 2026-12-15.** Items 1, 2 and 4 were merged, 3 and 5
were measured and not merged, 6 was dropped and 7 moved. The search is
unchanged (`bench` still visits 43,653,997 nodes), and the measurements are
in `docs/PROGRESS.md`. What M9 taught us: the slider attacks and the
double legality check were the costs worth removing; memory allocation was
not (1.6% of the work), and `Position` must stay within 128 bytes while it
is copied for every move (D32).

### Next: switch on POPCNT (D33)

Found on 2026-12-16 with a flamegraph of v0.5.0 (`perf` and `inferno`, run
in the cloud). Where the time goes:

| | `bench` (search) | `perft 6` |
|---|---|---|
| Making a move and checking it's legal (`make_move_if_legal`) | 49% | 84% |
| …of which "is this square attacked?" | 11% | 20% |
| Generating move lists | 14% | 11% |
| Evaluation | 14% | – |

Of the 14% in evaluation, 10% is counting bits (`Bitboard::count`), done in
about 15 steps because the build targets the oldest x86-64 CPUs and has no
POPCNT instruction. With `-C target-feature=+popcnt`, `bench 4` runs 14%
fewer instructions (2,098 M → 1,814 M, measured with cachegrind); `perft` is
unaffected, since it counts no bits. A smaller find: each magic-table
lookup first checks that the table is filled (`LazyLock`), about 1–2%.

The task: switch POPCNT on for every build (`.cargo/config.toml`, and the
Windows release workflow, whose `RUSTFLAGS` would override it), measure it
with `scripts/measure.py`, and update the user guide's CPU requirement.
Same search: `bench` still visits 43,653,997 nodes.
**Done 2026-12-16:** POPCNT is on for every x86-64 build
(`.cargo/config.toml`; the Windows workflow, CI's PEXT job and the PEXT
build instructions add `+popcnt` to their `RUSTFLAGS`). Next to `dev`,
averages of 10 runs: `bench` 27.4 M → 29.2 M nodes/s (+6.6 %) with the same
43,653,997 nodes; `perft 6` unchanged (−0.8 %, noise). `bench 4` runs
13.6 % fewer instructions (2,098 M → 1,814 M). See `docs/PROGRESS.md`.

### Next: `perft` on the command line

Found on 2026-12-16: `drochess perft 7` on the command line did nothing
visible. Only `bench` is read from the command line; any other word is
ignored, and the engine silently waits for UCI commands, which looks as if
it were still counting.

The task: `drochess perft N` counts like the console's `perft N` and exits,
as `drochess bench [depth]` does, and an unknown first word prints a short
usage message and exits with an error instead of waiting. A test for each,
and the user guide updated.
**Done 2026-12-16:** `drochess perft N` prints the console's `perft N` for
the start position and exits; an unknown word, or `perft` without a valid
depth, prints the usage to standard error and exits with status 2. Tested
by running the real binary (`tests/command_line.rs`).

### Search milestones (S1, S2, …)

Search milestones are named S1, S2, … (decided 2026-12-15). Their order and
scope are planned with the author before the first one starts. The
candidates:

#### S1: Iterative deepening and a transposition table → release **v0.6.0**

Planned with the author on 2026-12-16. Iterative deepening searches depth
1, then 2, … up to the set depth, and tries each round's best move first in
the next. The transposition table (D31) remembers searched positions: the
same position reached by another move order, in a later round or on a
later move is looked up instead of searched again, and its remembered best
move is searched first. Together they reach the same depth with much less
work. No clock yet: the depth is still fixed.

- **Who:** each step in its own session, briefed and reviewed by the
  coordinator session; the author merges.
- **Docs:** each step adds its plain-language explanation to
  `docs/ARCHITECTURE.md` and a row to `docs/PROGRESS.md`.
- **Options** (D34): run-time UCI options, since they are read once per
  move and cost no speed.

1. **Iterative deepening.** Depth 1, 2, … up to the set depth; at the root,
   the previous round's best move is searched first. One `info` line per
   finished depth: `depth`, `score`, `nodes`, `time` and the planned line
   (`pv`). Success: at the same depth and seed it finds exactly the same
   scores and the same moves as `v0.5.0` (the random choice among equal
   moves must pick the same one). It is merged even if `bench` is a little
   slower, since it repeats the shallow rounds; the time is recorded as
   measured.
   **Done 2026-12-16:** same moves and scores as `v0.5.0` (all 49 bench
   positions at depths 4 and 5, three seeds: 294 of 294 identical, plus a
   test against a direct search). The shallow rounds cost about 9 % extra,
   and searching the previous best move first saves about as much: `bench`
   visits 42,621,456 positions instead of 43,653,997 and takes about the
   same time (1.54 s → 1.49 s). Strength −7 ± 40 Elo against `v0.5.0`
   (0 within the margin). See `docs/PROGRESS.md`.
2. **Transposition table** (D31, D34). 16-byte slots: the rest of the
   position's Zobrist key (to tell positions that share a slot apart), the
   best move, the score (mate scores stored relative to the position), the
   depth searched and the kind of score (exact, at least, at most). A new
   result always replaces the old one in its slot. A remembered move is
   checked for legality before it is used. The table lasts for the whole
   game and is wiped by `ucinewgame`; `bench` wipes it before each of its
   positions, so its node count stays repeatable. Options: `Hash`, `Clear
   Hash`, `KeepHash`, `RandomTies` (D34). Measured by `bench` time with the
   table and without it (`Hash` 0), with the nodes saved, and by a 200-game
   match against `v0.5.0` at the same depth.
   **Done 2026-12-16:** `bench` visits 12,461,412 positions instead of
   42,621,456 and takes 0.60 s instead of 1.50 s (same build, `Hash` 16
   against 0; nodes per second drop by about a third, time by 60 %); at
   depth 6, 5.0 s instead of 16.0 s. `Hash` 0 searches exactly as before.
   The bench positions keep their moves and scores (147 of 147 at depths
   4–6 with seed 1). Strength +33 ± 38 Elo against `v0.5.0` (0 within the
   margin). Peak memory 18.6 MB. See `docs/PROGRESS.md`.
3. **Deeper defaults** (D34): `go` and `bench` both search depth 6 (today
   4 and 5). Measured on 2026-12-16 before S1: depth 6 takes about 0.4 s a
   move (21 s for all of `bench`), and S1 makes it cheaper. A match against
   `v0.5.0` at its depth 4 shows the strength gained. From here on,
   `bench`'s node count and speed are new reference numbers.
   **Done 2026-12-16:** both defaults are 6. `bench` visits 96,431,076
   positions (434,468,735 with `Hash` 0), the new reference, in about 5 s;
   a move takes about 106 ms on average, against about 2.7 ms for `v0.5.0`
   at depth 4. Strength: +387 ± 58 Elo against `v0.5.0` at its depth 4 (200
   games: 165 wins, 4 losses, 31 draws). See `docs/PROGRESS.md`.
4. **Release v0.6.0**, with notes on the findings as for v0.5.0.

**Released v0.6.0 on 2026-12-16.** Items 1–3 were merged (plus POPCNT, D33,
and `drochess perft N` before them). Iterative deepening plays the same
moves as `v0.5.0`; the transposition table cut `bench` at depth 5 from
42.6 M to 12.5 M positions (−71 %, time −60 %); depth 6 is now the default
and takes about 0.1 s a move, which scored +387 ± 58 Elo against `v0.5.0`
(165 wins, 4 losses, 31 draws). Costs: peak memory 2.7 → 18.7 MB, and a CPU
from about 2008 (D33). Measurements in `docs/PROGRESS.md`. What S1 taught
us: checking that the moves stay the same (294 of 294, 147 of 147) made
each search change safe to merge, and the table is what made depth 6
affordable. `bench` is now depth 6, so its node count and speed start a new
series.

#### S2: Quiescence search and MVV-LVA → release **v0.7.0**

Planned with the author on 2026-12-16. Today the search scores a position
as soon as it reaches its depth, even in the middle of an exchange: in a
planned line it may "win" a pawn with its last move without seeing the
recapture (the horizon effect). Quiescence search fixes that: at the end of
each line it keeps searching captures until the position is quiet. MVV-LVA
orders captures so that this stays fast.

1. **MVV-LVA capture ordering** (Sonnet). After the table's move, captures
   come first, the most valuable victim first and, among equal victims, the
   least valuable attacker first; then the quiet moves, in generation
   order. Only the order changes, so the scores stay the same (without the
   table exactly; with it, nearly) and fewer positions are searched.
   **Done 2026-12-16:** `bench` at depth 6 went from 96 M to 16.5 M
   positions and about 5.0 s to 1.6 s, with the same moves and scores on
   all 49 bench positions (see `docs/PROGRESS.md`).
2. **Quiescence search** (Opus; D35). At depth 0, instead of evaluating at
   once: "stand pat" (the side to move may decline to capture, so the
   evaluation is its floor), then every capture and queen promotion, in
   MVV-LVA order, until none improves the score. No checks (a later item).
   Option `Quiescence` (default on; off scores at depth 0 as today).
   - **Experiment:** a dedicated `pseudo_legal_captures` generator that
     produces only captures and promotions, instead of generating every
     move and filtering. Measured against the filtering version, and kept
     only if it is faster.
   - Measured by `bench` time, the time per move at depth 6, and a
     200-game match against step 1. Depth 6 stays the default unless a
     move then takes more than about 0.5 s on average; then a final step
     sets a new depth.
   **Done 2026-12-16:** `bench` at depth 6 went from 16.5 M to 73.7 M
   positions and about 1.5 s to 6.6 s (about 0.135 s a position, so depth
   6 stays). The dedicated capture generator made it 35 % faster than
   filtering and is kept. Known limits, for a later item: no check
   handling, mate or stalemate detection inside quiescence. Against step
   1: +217 ± 51 Elo over 200 games (see `docs/PROGRESS.md`).
3. **Release v0.7.0** (Sonnet).
   **Done 2026-12-16** (see `docs/PROGRESS.md`): quiescence search with
   MVV-LVA ordering, `Quiescence` option; depth 6 stays; strength against
   `v0.6.0`: +241 ± 49 Elo (142 wins, 22 losses, 36 draws).

**Released v0.7.0 on 2026-12-16.** S2 is done. Move ordering by MVV-LVA cut
`bench` from 96 M to 16.5 M positions; quiescence search then brought it
to 73.7 M (about 0.135 s a position, so depth 6 stays) and scored +217 ± 51
Elo against S2.1. What S2 taught us: the dedicated captures-only generator
was 35 % faster than generating every move and filtering; the first
quiescence attempt, which also searched every reply to a check, exploded
to 560 M nodes and was dropped; and the first MVV-LVA version used a
fixed-size buffer that could not hold a long pseudo-legal list, which a
test now pins. Measurements in `docs/PROGRESS.md`.

#### S3: Piece-square tables

Planned with the author on 2026-12-17 (D36). The evaluation counts only
material, so the engine can't tell a knight in the centre from one in the
corner, and shuffles pieces aimlessly in quiet positions. Piece-square
tables give each piece a bonus or penalty for the square it stands on.

1. **Piece-square tables** (Sonnet; D36). The Simplified Evaluation
   Function's tables (Tomasz Michniewski), with a middlegame and an endgame
   king table switched by that source's rule. Black reads them mirrored.
   Computed from scratch in `evaluate`. Option `PieceSquareTables` (check,
   on by default, like `Quiescence`; off scores material only, as today).
   - Tests: flipping the board (colours swapped, mirrored top to bottom)
     doesn't change the evaluation, on many positions; a few hand-checked
     positions (a knight on e4 beats one on a1, the king's table switches
     in the endgame).
   - Measured by `bench` time and a 200-game match against `v0.7.0`.
     `bench` node counts change, since the moves change.
   **Done 2026-12-17:** `bench` at depth 6 went from
   73.7 M positions and about 6.3 s to 130.5 M and about 12.5 s (about
   0.255 s a position, so depth 6 stays). With the option off, `bench` still
   gives 73,652,489. The match against `v0.7.0`: 194 wins, 4 losses, 2 draws
   (97.5 %), +636 ± 198 Elo; at that score the Elo figure is very imprecise.
2. **Release:** postponed (2026-12-17). S3 is released together with S4 as
   **v0.7.1**, so the engine's next release also handles the clock.
3. *Optional, decided after step 1:* **tapered evaluation**: a middlegame
   and an endgame table for every piece (for example PeSTO's), blended by
   how much material is left, with its own option.

#### S4: UCI and time management → release **v0.7.1** (with S3)

Planned with the author on 2026-12-17 (D37). Today `go` reads only `depth`,
the search runs on the thread that reads commands, and it can't stop early:
`stop` and `isready` wait until it finishes, and `go infinite`, `movetime`
and the clock are ignored. GUIs such as En Croissant then seem to freeze.
Threads are new to the engine, so S4 comes in small steps, each explained
to the author before anything is pushed:

1. **A search that can stop early** (Opus; D37), still on one thread. Every
   2,048 nodes the search checks whether to stop; an interrupted depth is
   thrown away and the last completed depth answers. Brings `go movetime`
   and `go nodes`.
   **Done 2026-12-17:** `go nodes` stops at exactly N nodes and `go
   movetime` at its deadline; without limits `bench` 6 still gives
   130,517,579 nodes, and the check costs no measurable speed.
2. **The search on its own thread** (Opus; D37). The main thread keeps
   reading commands: `stop` interrupts, `isready` answers at once, `quit`
   stops cleanly, `go infinite` searches until `stop`.
   **Done 2026-12-17:** the table and the random number generator move to
   the search thread and come back when it ends; during `go infinite`, any
   other command stops it first (D37). `bench` 6 still gives 130,517,579
   nodes.
3. **Time management:** `wtime`, `btime`, `winc`, `binc` and `movestogo`
   become a time budget for each move, with a soft limit (don't start a
   new depth) and a hard limit (stop now). Model decided when it starts.
   **Done 2026-12-17:** with 10 s each the engine answers after about
   0.5 s (depth 7 after 1. e4 e5); the `Move Overhead` option (50 ms)
   guards against lag. A later idea: don't start a depth that won't finish
   before the hard limit.
4. **Release v0.7.1** with S3 and S4 (Sonnet). Its match is played at
   equal time on the clock, not at equal depth.
   **Done 2026-12-17:** against `v0.7.0` at 10 s + 0.1 s: 198 wins, 1
   loss, 1 draw in 200 games (99.25 %), too lopsided for a precise Elo
   figure. `v0.7.0` can't read the clock and always searches 6 half-moves.

**Released v0.7.1 on 2026-12-17.** S3 and S4 are done. The piece-square
tables gave the biggest strength jump so far, but almost doubled `bench`
(fewer tied scores, so fewer cut-offs). S4 made the engine a proper UCI
engine: it stops on command, thinks on its own thread and plays on the
clock, so GUIs such as En Croissant no longer seem to freeze. What S4
taught us: small, explained steps work well for thread code; every step
kept `bench` at exactly 130,517,579 nodes. Measurements in
`docs/PROGRESS.md`.

Versions are bumped in smaller steps from here (decided 2026-12-17, D27):
the S3 and S4 release is **v0.7.1**, not v0.8.0.

#### T1: Tests and tooling → release **v0.7.2**

Planned with the author on 2026-12-17, to start after S4. Each step is
small; where it fits, a step's docs ride in its own pull request.

1. **Slow tests in CI:** the `#[ignore]` tests (deep perft and the `bench`
   node counts) run in a release build on every pull request, so they no
   longer depend on someone remembering them.
   **Done 2026-12-18:** the job "Slow tests (release)" in `ci.yml` runs all
   10 (`cargo test --release -- --ignored`, about a minute).
2. **Rust 2024 edition and a pinned toolchain:** `edition = "2024"` and a
   `rust-toolchain.toml` with the current stable Rust, so CI, cloud
   sessions and the author's PC build with the same compiler.
   **Done 2026-12-18:** Rust 1.100.1, edition 2024 (D38). `cargo fix
   --edition` changed nothing; the rest was rustfmt's 2024 style and one
   clippy `collapsible_if`. CI installs the toolchain with `rustup show`.
3. ~~SPRT matches~~ and 4. ~~steady speed numbers on the author's PC~~:
   moved to [Later](#later-not-scheduled) (2026-12-19). SPRT comes back
   with the first change that needs a close match (S6). The author's PC
   can be reached through Remote Control and settles close speed results
   (M10's rule), but isn't the default measuring machine.
5. **Release v0.7.2.**
   **Done 2026-12-19:** T1 steps 1 and 2. No match: the moves are the
   same as v0.7.1's (`bench` 6 still gives 130,517,579 nodes).

**Released v0.7.2 on 2026-12-19.** CI now runs the slow tests on every
pull request, and every machine builds with the same Rust (1.100.1,
edition 2024).

#### M10: Performance, round 2 → release **v0.7.3**

Planned with the author on 2026-12-19, from a profile of v0.7.1's `bench`
and a reading of Stockfish, Weiss and Viridithas (how strong engines store
the board, list and sort moves, make moves and evaluate). Raw speed only:
**every step keeps exactly the same moves** (`bench` 6 stays at
130,517,579 nodes, tests unchanged), so no matches. Speed is measured with
`scripts/measure.py` on the cloud machine; a result under about 5 % is
checked on the author's PC. Copy-make stays (D12, D32).

What the profile showed (bench 5, upper limits per item): looking up
"which piece is on this square" by scanning 12 bitboards about 14 %;
sorting captures with a key recomputed on every comparison about 9 % more;
a new heap move list per position about 10 %; copying `Position` two or
three times per move about 10 %; evaluation from scratch about 11 %.

1. **A move list on the stack, with each move's score stored once**
   (Sonnet; one gate on the finished pull request). A fixed-size list
   instead of a `Vec` per position, holding each move next to its ordering
   key, computed once and reused by the sort. An experiment with the keys
   alone gave about −8 % with the same node count.
   **Done 2026-12-19:** `bench` +4.1 % (10.67 → 11.11 M/s, same
   130,517,579 nodes), `perft 6` −2.4 % (inside the spread). Under the −8 %
   of the experiment, and under 5 %, so checked on the author's PC
   (Windows): `bench` 6 17.01 s → 13.48 s, **+26 %** speed, 10 alternating
   runs each.
2. **Copy the position once per move** (Sonnet; one gate). `make_move` and
   `make_move_if_legal` write the new position once, where it is used,
   instead of copying it two or three times.
   **Done 2026-12-19:** `make_move_into` and `make_move_if_legal_into` write
   into one slot per node: one 128-byte copy per move instead of three. Same
   130,517,579 nodes. `bench` +4.4 % (11.15 → 11.64 M/s), `perft 6` +2.0 %
   (inside the spread). Under 5 %, so checked on the author's PC (Windows):
   `bench` 6 13.76 s → 13.15 s, **+4.7 %**, 10 alternating runs each.
3. **Incremental evaluation** (Opus; design and code gates). `Position`
   keeps the material and table score of every piece but the kings up to
   date in `make_move`; the two kings are looked up at evaluation time,
   since the king's table switches in the endgame.
4. **Release v0.7.3** (no match: same moves; `bench` speed against v0.7.2).

#### M11: Board layout → release **v0.7.4**

Planned 2026-12-19, after M10: six piece-type and two colour bitboards
instead of twelve piece bitboards, plus a "mailbox" of 4 bits per square,
so "which piece is on e4" is one read instead of up to twelve bitboard
tests, as in Stockfish and Weiss. About 112 bytes, so `Position` stays
within 128 (D32). Opus, design and code gates, perft checked. Same moves.

#### M12: Move generation speed

Planned 2026-12-19, after M11. Target: **100 M positions a second** in
`perft 6` on the cloud machine (about 45–48 M today), with bulk counting
(the last level counts legal moves without making them), recorded next to
the figure with every leaf made. Needs legal move generation with pins
and check masks (D11), so most moves are known legal without making them,
as in Stockfish. Whether make/unmake is then worth it is decided there.

#### S6: Smarter search (changes play)

Recorded 2026-12-19, kept apart from the raw-speed work; each needs a
match (SPRT comes back here):

- **Null-move pruning** (step 1; moved from "Later" on 2026-12-19; Opus,
  design and code gates). When the side to move is already at or above
  `beta`, it passes, and a shallower search (by R = 2 + depth / 4) decides
  whether even that holds; then the position is cut off. Not in check, not
  with only king and pawns (zugzwang), not twice in a row, never at the
  root. A run-time option `NullMove` (on by default) turns it off.
  **Done 2026-12-19:** +133 ± 43 Elo against `v0.7.2`
  (200 games at 10+0.1: 114 W, 41 L, 45 D). `bench` 6 130,517,579 →
  123,483,763 nodes (−5 %; −41 % without position 37, which is nearly all
  quiescence), time −12 % against `dev`. With `NullMove` off, the old
  count exactly.
- **Skip losing captures in quiescence**, first a simple test (a more
  valuable piece takes a defended one), then SEE (static exchange
  evaluation). An experiment cut `bench` 6 from 130.5 M to 53.3 M
  positions; whether it plays better is not yet known. Delta pruning was
  also tried: −1 % positions and slower, dropped.
- **Killer moves and the history heuristic** for quiet moves. Today 86 %
  of main-search cut-offs come from the first move tried.
- **Don't start a depth that won't finish** before the hard time limit
  (seen in S4.3: about 1.4 s lost at 10 s + 1 s).

#### Later search milestones

The remaining search and evaluation features (D18), with piece-square
tables as S3 and the clock as S4 (both above), and analysis as S5
(decided 2026-12-16):

1. **S5: Analysis** (added 2026-12-16). What GUIs with an analysis view
   (En Croissant, Nibbler, Arena) use, on top of S4's `go infinite` and
   `stop`:
   - the `MultiPV` option: the best N moves, each with its exact score and
     line, not only the best one;
   - more `info` fields: `seldepth` (the longest line, quiescence
     included), `hashfull` (how full the table is), `currmove` and
     `currmovenumber`;
   - more `go` limits: `nodes`, `mate` and `searchmoves`.

## Later (not scheduled)

- Make/unmake in place instead of copy-make (D12). Kept out of M9 as a
  hard item (2026-12-15); revisited in M12. Legal move generation with
  pins (D11) is part of M12.
- SPRT matches in `scripts/match.py` (T1 step 3, moved here 2026-12-19;
  comes back with S6).
- Choosing PEXT at run time when the CPU supports it (see M9.2).
- A second, faster official build for newer CPUs (x86-64-v3: AVX2 and BMI2,
  Intel from 2013 and AMD from 2015), next to the one that runs on any CPU
  from about 2008 (D33).
  It would raise the inline-copy limit and allow PEXT in every such build.
- Tapered (PeSTO-style) evaluation (S3 step 3, optional).
- Further search features beyond S6: late-move reductions, checks in
  quiescence search (null-move pruning moved to S6 step 1, 2026-12-19).
- Using more than one CPU core (2026-12-16). Today the engine runs on one
  thread, which on a 20-thread desktop shows as about 5% CPU.
  - Multi-threaded perft: each first move counted on its own thread.
    Simple, and on such a desktop it could make `perft 7` many times
    faster. It changes no counts, only the time.
  - Multi-threaded search (Lazy SMP: several threads search the same
    position and share the transposition table). Only after S1 has added
    that table, and with a `Threads` option (default 1).
- Smarter transposition-table replacement: keep the deeper result, or two
  results per slot (one deepest, one newest), as strong engines do (S1
  starts with "always replace", 2026-12-16).
- A friendly message instead of a crash ("illegal instruction") when the
  engine is started on a CPU without POPCNT (D33), like PEXT's start-up
  check.

## Open questions

- **When does `dev` get merged into `main`?** `main` is the default branch on
  GitHub. Proposal: merge `dev` into `main` at each release, so `main`
  always holds the latest released version.
- **Version numbers.** Released so far: v0.2.0 (plays legal moves), v0.3.0
  (searches; the done line) and v0.4.0 (documented). M9 ends with v0.5.0.
  v1.0.0 was meant for Lichess, which is postponed.
