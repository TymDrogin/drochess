# Progress

One row per milestone or search feature (decision D23), so progress is visible over time.

Two tables, one row per milestone in each: what the engine does, then what
the code looks like. Notes on each row follow the tables.

### Engine

| Version / change | Date | Speed (nodes/s, `bench`) | Move generation (nodes/s, `perft 6`) | Strength (Elo vs previous) | Release binary | Peak memory |
|---|---|---|---|---|---|---|
| `v0.1.0` hand-written engine | 2026-12-14 | 0 | – | 0 | 432 KB (352 KB stripped) | 2.0 MB |
| M1: restructure | 2026-12-14 | 0 | – | 0 | 432 KB (352 KB stripped) | 2.0 MB |
| M2: correct position | 2026-12-14 | 0 | – | 0 | 391 KB (320 KB stripped) | 2.0 MB |
| M3: correct move generation | 2026-12-14 | 0 | 32 M | 0 | 404 KB (333 KB stripped) | 2.0 MB |
| M4: UCI, `v0.2.0` | 2026-12-14 | 0 | 30 M | 0 (first UCI build) | 457 KB (378 KB stripped) | 2.1 MB |
| M5: measuring | 2026-12-14 | 38.0 M (71,817,540 nodes) | 40 M | −16 ± 17 vs `v0.2.0` | 487 KB (403 KB stripped) | 2.1 MB |
| M6: search, `v0.3.0` | 2026-12-14 | 11.4 M (43,653,997 nodes) | 40 M | won 200 of 200 vs `v0.2.0` | 494 KB (410 KB stripped) | 2.0 MB |
| M7: documentation, `v0.4.0` | 2026-12-14 | 8.9 M (43,653,997 nodes) | 33 M | 0 (no engine change) | 494 KB (410 KB stripped) | 2.2 MB |
| M9.1: magic bitboards | 2026-12-15 | 13.1 M (43,653,997 nodes) | 47 M | 0 (same search) | 494 KB (409 KB stripped) | 2.7 MB |
| M9.2: PEXT (opt-in) | 2026-12-15 | 13.5 M (43,653,997 nodes) | 48 M | 0 (same search) | 494 KB (409 KB stripped) | 2.7 MB |
| M9.4: lazy legality check | 2026-12-15 | 27.2 M (43,653,997 nodes) | 46 M | 0 (same search) | 495 KB (409 KB stripped) | 2.7 MB |
| M9: performance, `v0.5.0` | 2026-12-15 | 22.9 M (43,653,997 nodes) | 41 M | 0 (same search) | 495 KB (409 KB stripped) | 2.7 MB |
| POPCNT (D33) | 2026-12-16 | 29.2 M (43,653,997 nodes) | 47 M | 0 (same search) | 494 KB (409 KB stripped) | 2.7 MB |
| S1.1: iterative deepening | 2026-12-16 | 28.7 M (42,621,456 nodes) | 46 M | −7 ± 40 vs `v0.5.0` | 520 KB (431 KB stripped) | 2.7 MB |
| S1.2: transposition table | 2026-12-16 | 19.0 M (12,461,412 nodes) | 49 M | +33 ± 38 vs `v0.5.0` | 527 KB (437 KB stripped) | 18.6 MB |
| S1.3: depth 6 | 2026-12-16 | 18.6 M (96,431,076 nodes, depth 6) | 45 M | +387 ± 58 vs `v0.5.0` (depth 6 vs 4) | 527 KB (437 KB stripped) | 18.6 MB |
| S1: search, `v0.6.0` | 2026-12-16 | 18.6 M (96,431,076 nodes, depth 6) | 44 M | +387 ± 58 vs `v0.5.0` (depth 6 vs 4) | 527 KB (437 KB stripped) | 18.7 MB |
| S2.1: MVV-LVA | 2026-12-16 | 10.8 M (16,500,601 nodes, depth 6) | not run | not measured | 546 KB (453 KB stripped) | 18.6 MB |
| S2.2: quiescence search | 2026-12-16 | 11.1 M (73,652,489 nodes, depth 6) | 48 M | +217 ± 51 vs S2.1 | 541 KB (449 KB stripped) | 18.6 MB |
| S2: quiescence search, `v0.7.0` | 2026-12-16 | 11.5 M (73,652,489 nodes, depth 6) | 48 M | +241 ± 49 vs `v0.6.0` | 541 KB (449 KB stripped) | 18.7 MB |
| S3.1: piece-square tables | 2026-12-17 | 10.4 M (130,517,579 nodes, depth 6) | not run | +636 ± 198 vs `v0.7.0` (194 W, 4 L, 2 D) | 544 KB (452 KB stripped) | 18.7 MB |
| S4.1: interruptible search | 2026-12-17 | 6.8 M (130,517,579 nodes, depth 6) | not run | 0 (same search without limits) | 548 KB (456 KB stripped) | 18.6 MB |
| S4.2: search thread | 2026-12-17 | 6.4 M (130,517,579 nodes, depth 6) | not run | 0 (same search) | 572 KB (471 KB stripped) | 18.6 MB |
| S4.3: time management | 2026-12-17 | 7.0 M (130,517,579 nodes, depth 6) | not run | not measured (played at the release, v0.7.1) | 576 KB (474 KB stripped) | 18.7 MB |
| S3 + S4: piece-square tables, UCI and time management, `v0.7.1` | 2026-12-17 | 8.6 M (130,517,579 nodes, depth 6) | not run | won 198, lost 1, drew 1 of 200 vs `v0.7.0` at 10+0.1 (too lopsided for an Elo figure) | 576 KB (474 KB stripped) | 18.7 MB |
| T1.2: Rust 2024 and pinned toolchain | 2026-12-18 | 10.0 M (130,517,579 nodes, depth 6) | not run | 0 (same search) | 570 KB (465 KB stripped) | 18.7 MB |
| T1: tests and tooling, `v0.7.2` | 2026-12-19 | 8.2 M (130,517,579 nodes, depth 6) | 40 M | 0 (same moves as `v0.7.1`) | 570 KB (465 KB stripped) | 18.7 MB |
| M10.1: move list on the stack | 2026-12-19 | 11.1 M (130,517,579 nodes, depth 6) | 46 M | 0 (same moves as `v0.7.2`) | 563 KB (459 KB stripped) | 18.7 MB |
| M10.2: one copy per move | 2026-12-19 | 11.6 M (130,517,579 nodes, depth 6) | 51 M | 0 (same moves as `v0.7.2`) | 564 KB (460 KB stripped) | 18.7 MB |
| S6.1: null-move pruning | 2026-12-19 | 12.1 M (123,483,763 nodes, depth 6) | 47 M | +133 ± 43 vs `v0.7.2` (114 W, 41 L, 45 D) | 565 KB (461 KB stripped) | 18.6 MB |

### Code

| Version / change | PRs | Engine code lines | Test code lines | Comment lines | Tests passing | Clippy warnings | Panic sites | `unsafe` | Dependencies | Release build |
|---|---|---|---|---|---|---|---|---|---|---|
| `v0.1.0` hand-written engine | – | 1,522 | 154 | 96 | 14 | 96 | 24 | 3 | 15 | 9.8 s |
| M1: restructure | 5 | 1,563 | 197 | 96 | 17 | 41 | 25 | 3 | 15 | 9.1 s |
| M2: correct position | 6 | 1,603 | 467 | 88 | 40 | 35 | 22 | 3 | 6 | 7.1 s |
| M3: correct move generation | 5 | 1,782 | 1,085 | 100 | 96 (+6 ignored) | 24 | 10 | 0 | 6 | 7.8 s |
| M4: UCI, `v0.2.0` | 3 | 2,013 | 1,414 | 103 | 128 (+6 ignored) | 0 | 9 | 0 | 7 | 8.8 s |
| M5: measuring | 3 | 2,136 | 1,443 | 106 | 131 (+6 ignored) | 0 | 10 | 0 | 7 | 6.2 s |
| M6: search, `v0.3.0` | 4 | 2,407 | 1,713 | 107 | 156 (+6 ignored) | 0 | 10 | 0 | 7 | 6.8 s |
| M7: documentation, `v0.4.0` | 7 | 2,411 | 1,713 | 109 | 159 (+6 ignored) | 0 | 13 | 0 | 7 | 7.9 s |
| M9.1: magic bitboards | 1 | 2,664 | 1,777 | 119 | 164 (+6 ignored) | 0 | 15 | 2 | 7 | 6.7 s |
| M9.2: PEXT (opt-in) | 1 | 2,812 | 1,827 | 136 | 164 (+6 ignored) | 0 | 15 | 5 | 7 | 6.9 s |
| M9.4: lazy legality check | 1 | 2,818 | 1,884 | 138 | 165 (+6 ignored) | 0 | 15 | 5 | 7 | 7.0 s |
| M9: performance, `v0.5.0` | 11 | 2,813 | 1,884 | 138 | 165 (+6 ignored) | 0 | 15 | 5 | 7 | 8.3 s |
| POPCNT (D33) | 1 | 2,813 | 1,884 | 138 | 165 (+6 ignored) | 0 | 15 | 5 | 7 | 7.0 s |
| S1.1: iterative deepening | 1 | 2,833 | 2,211 | 137 | 175 (+6 ignored) | 0 | 15 | 5 | 7 | 6.8 s |
| S1.2: transposition table | 1 | 2,991 | 2,645 | 141 | 199 (+8 ignored) | 0 | 15 | 5 | 7 | 7.8 s |
| S1.3: depth 6 | 1 | 2,991 | 2,652 | 141 | 200 (+8 ignored) | 0 | 15 | 5 | 7 | 7.4 s |
| S1: search, `v0.6.0` | 9 | 2,991 | 2,652 | 141 | 200 (+8 ignored) | 0 | 15 | 5 | 7 | 7.3 s |
| S2.1: MVV-LVA | 0 | 2,991 | 2,719 | 141 | 202 (+8 ignored) | 0 | 15 | 5 | 7 | 6.7 s |
| S2.2: quiescence search | 0 | 2,872 | 3,137 | 135 | 210 (+9 ignored) | 0 | 15 | 5 | 7 | 8.5 s |
| S2: quiescence search, `v0.7.0` | 5 | 2,872 | 3,145 | 136 | 211 (+9 ignored) | 0 | 15 | 5 | 7 | 7.3 s |
| S3.1: piece-square tables | 1 | 2,985 | 3,337 | 147 | 219 (+9 ignored) | 0 | 15 | 5 | 7 | 7.5 s |
| S4.1: interruptible search | 1 | 3,123 | 3,696 | 160 | 234 (+10 ignored) | 0 | 15 | 5 | 7 | 9.9 s |
| S4.2: search thread | 1 | 3,255 | 3,827 | 166 | 242 (+10 ignored) | 0 | 15 | 5 | 7 | 9.5 s |
| S4.3: time management | 1 | 3,335 | 3,954 | 169 | 253 (+10 ignored) | 0 | 15 | 5 | 7 | 9.3 s |
| S3 + S4: piece-square tables, UCI and time management, `v0.7.1` | 7 | 3,335 | 3,954 | 169 | 253 (+10 ignored) | 0 | 15 | 5 | 7 | 11.7 s |
| T1.2: Rust 2024 and pinned toolchain | 0 | 3,335 | 3,952 | 169 | 253 (+10 ignored) | 0 | 15 | 5 | 7 | 7.1 s |
| T1: tests and tooling, `v0.7.2` | 2 | 3,335 | 3,952 | 169 | 253 (+10 ignored) | 0 | 15 | 5 | 7 | 9.3 s |
| M10.1: move list on the stack | 0 | 3,460 | 3,985 | 170 | 256 (+10 ignored) | 0 | 15 | 7 | 7 | 6.3 s |
| M10.2: one copy per move | 0 | 3,465 | 4,000 | 170 | 256 (+10 ignored) | 0 | 15 | 7 | 7 | 8.0 s |
| S6.1: null-move pruning | 0 | 3,393 | 4,297 | 165 | 265 (+11 ignored) | 0 | 15 | 7 | 7 | 7.0 s |

### Notes

- **`v0.1.0`:** no search yet. Memory measured while running the demo in
  `main.rs`, since there is no `bench`. Most clippy warnings are dead code.
- **M1:** code moved into `types`, `position` and `movegen`; `Bitboard`
  newtype. Same demo output and sizes as `v0.1.0`, so the newtype costs
  nothing. Clearing dead code more than halved the clippy warnings.
- **M2:** castling rights as flag bits, en passant as `Option<Square>`, `u16`
  full-move counter, no parsing panics, Zobrist keys from one compile-time
  stream, `Position::to_fen`, display from White's side. Removing `rand` and
  `once_cell` made the binary smaller, cut dependencies from 15 to 6 and the
  build time by about 2 s. Test code more than doubled, from the test-first
  bug fixes.
- **M3:** slider attacks fixed (two bugs in one bishop mask) and the PEXT
  code removed; pseudo-legal moves for every piece; `is_square_attacked`;
  legal castling; `make_move` with an incremental Zobrist hash, checked
  against a full recompute in debug builds; `legal_moves`, `perft` and
  `perft_divide`. All six standard perft positions match their published
  counts at every depth (up to 193,690,690 nodes for Kiwipete at depth 5).
  Removing PEXT took `unsafe` to 0. Panic sites fell from 22 to 10 as the
  `todo!()` stubs went. Test code more than doubled again, to 1,085 lines.
  The 24 clippy warnings were measured before the tidy-up (PR #27), which
  brought clippy to 0 and made CI fail on any new warning
  (`-D warnings`).
- **M4:** the UCI loop (`uci`, `isready`, `ucinewgame`, `position`, `go`,
  `stop`, `quit`, `setoption`), the debug commands `d`, `perft` / `go perft`
  and `play`, and a `go` that plays a random legal move. `fastrand` is the
  one new dependency (D28), which makes 7 crates, and it gives the first real
  option, `Seed`. The board now prints as an ASCII grid. Strength stays 0:
  `v0.1.0` couldn't speak UCI, so there is nothing to play against yet; the
  first Elo comes in M5. Instead, a fastchess match of the engine against
  itself (200 games at 2 s + 0.02 s, about 70,000 plies) finished with no
  illegal moves, crashes or time losses: 24 mates, 7 stalemates and 169
  draws by material, the 50-move rule or repetition. Speed is perft for depths
  1 to 6 again (4.2 s), the same as M3 within run-to-run noise. Peak memory
  is a UCI session with `go`, `perft 5` and a `play` move.
- **M5:** the first row measured by `scripts/measure.py`. New: `bench`
  (Stockfish's 49 standard positions, counted with perft at depth 4 until
  the search exists), `scripts/match.py` (fastchess matches between any two
  builds) and a 500-opening book. Speed is `bench` for the first time, so it
  can't be compared with the perft numbers above. This session's machine is
  also faster: `v0.2.0` and this build both run start-position `perft 6` at
  40 M nodes/s here, against 30 M/s in the M4 session, and the release
  build took 6.2 s instead of 8.8 s. Strength −16 ± 17 is 0 within its
  margin, as expected: both builds play random moves. The one new panic
  site is `bench` refusing a broken built-in position, an internal bug by
  definition. The 30 KB of extra binary is `bench`'s positions and the
  command-line argument handling.
- **M6:** the engine searches. Material evaluation and negamax (M6.1),
  alpha-beta pruning with an `AlphaBeta` option (M6.2) and draw detection
  from the Zobrist history plus the 50-move rule (M6.4), at a fixed depth:
  `go` searches 4 half-moves, `bench` 5. Time management, quiescence,
  capture ordering and piece-square tables moved to after M8. Each step's
  match: M6.1 vs `v0.2.0` +798 ± 340 (196 wins, 4 draws), M6.2 vs M6.1
  +503 ± 104 (mostly from depth 4 instead of 3, which pruning made
  affordable), M6.4 vs M6.2 +2 ± 38. Against `v0.2.0` this build won all
  200 games, so its Elo can't be measured (a 100 % score is infinite on
  the Elo scale). Done line (D1): 20 games against itself at 10 s + 0.1 s
  with no illegal moves, crashes or time losses. `bench` now counts search
  nodes at depth 5, so its speed can't be compared with M5's perft-based
  number: 11.4 M nodes/s, lower because every node is played and
  evaluated, and a cutoff throws away moves that were generated and
  test-played for legality. The move-generation column is unchanged
  (40 M, −1.8 % next to M5 on the same machine, within noise). The search
  allocates almost nothing (a move list per node and the history), so peak
  memory is still the 2.0 MB baseline. Release PR included in the PR
  count.
- **M7:** documentation, no engine change. Every public item has a `///`
  description, and `#![warn(missing_docs)]` plus a CI job that runs
  `cargo doc` with warnings as errors keep it that way (M7.1). The API docs
  are published to GitHub Pages after every merge into `dev`, at
  <https://tymdrogin.github.io/drochess/> (M7.4). `docs/ARCHITECTURE.md`
  explains how the engine works (M7.2) and `docs/USER_GUIDE.md` how to use
  it (M7.3). The search is untouched, so the bench node count is identical
  to M6's and no match was played (Elo 0 by construction). Next to `v0.3.0`
  on the same machine, bench speed was −0.4 % and `perft 6` +1.3 %: noise.
  The absolute numbers are lower than M6's because this session's cloud
  machine is slower (sessions vary by about 25 %). The binary is
  byte-for-byte the same size, since comments don't reach it; peak memory
  2.2 MB vs 2.0 MB is noise, since the code that runs is the same. The
  3 new tests and 3 new "panic sites" are the same thing: the three code
  examples in the docs run as tests, and each calls `.unwrap()` on a value
  it knows is there. PRs 42 to 47 plus the release PR.
- **M9.1:** rook, bishop and queen attacks by magic bitboards, using
  Volker Annuss's published fixed-shift fancy magics
  (<http://www.talkchess.com/forum/viewtopic.php?p=727500&t=64790>; the
  Chess Programming Wiki couldn't be reached from the session, so the
  numbers were taken from the `shakmaty` crate's copy, which credits the
  same post). Rooks and bishops share one table: the published set spans
  88,772 entries; ours has 90,498 (707 KB) so every index the lookup can
  compute is in bounds without a check. It is filled at start-up from the
  ray-walking functions, which stay as the reference an exhaustive test
  compares against (D14). Next to `dev` on the same machine, averages of
  10 runs: `bench` 11.20 M (±1.6 %) → 13.05 M (±1.8 %) nodes/s, +16.5 %,
  same 43,653,997 nodes; `perft 6` 39.9 M (±1.8 %) → 47.2 M (±2.3 %),
  +18.4 %. Perft counts and the search are unchanged, so no match was
  played. The binary is the same size (494,840 → 494,304 bytes), since the
  table isn't stored in it; peak memory during `bench` rose from 1.9 MB to
  2.7 MB, mostly the table. The 2 `unsafe` are the two table lookups (D30), each
  with a compile-time bounds proof. The 2 new panic sites are the
  `.unwrap()`s of the new doc example on `rook_attacks` (the ray-walking
  one kept its own). 5 new tests: the exhaustive rook and bishop checks,
  the full-board check, the table size, and that doc example.
- **M9.2:** an opt-in `pext` Cargo feature: rook and bishop attacks index
  per-square tables by the BMI2 `pext` instruction instead of magic numbers.
  The row is the default (magic) build, whose engine code is unchanged:
  next to `dev`, averages of 10 runs, `bench` 13.29 M (±0.9 %) → 13.53 M
  (±1.0 %) nodes/s, `perft 6` 46.7 M (±4.1 %) → 48.1 M (±4.3 %), within
  run-to-run noise; same 43,653,997 nodes. The default binary contains no
  BMI2 instructions (checked with `objdump`). The PEXT build needs BMI2 at
  compile time (`RUSTFLAGS="-C target-feature=+bmi2"`, a `compile_error!`
  otherwise) and exits with a message on a CPU without it. Magic against
  PEXT on an Intel Xeon @ 2.30 GHz (family 6, model 173, a Granite Rapids
  cloud VM, fast `pext`), two rounds of 10 runs each, the builds taking
  turns:

  | | Magic (default) | PEXT |
  |---|---|---|
  | `bench`, round 1 | 12.96 M (±7.6 %) | 12.65 M (±8.1 %), −2.4 % |
  | `bench`, round 2 | 12.70 M (±7.5 %) | 13.11 M (±6.1 %), +3.3 % |
  | `perft 6`, round 1 | 47.3 M (±5.1 %) | 47.1 M (±4.0 %), −0.4 % |
  | `perft 6`, round 2 | 43.9 M (±13.7 %) | 42.9 M (±8.8 %), −2.2 % |
  | Node counts | 43,653,997; perft 119,060,324 | the same |
  | Peak memory (`bench`) | 2.75 / 2.68 MB | 2.73 / 2.78 MB |
  | Attack table | 90,498 entries (707 KB), shared slices | 107,648 entries (861 KB), one per blocker set |
  | Release binary | 494,352 B (409,184 stripped) | 493,976 B (408,840 stripped) |

  Conclusion: on this CPU PEXT is no faster than magic; the differences
  change sign between rounds and are well inside the spread, so magic stays
  the default (D14). The 3 new `unsafe` are in the PEXT module (the
  intrinsic and its two table lookups, D30), counted although the default
  build doesn't compile it; the same goes for its lines of code. The test
  count is unchanged: the exhaustive checks now take the lookup as a
  parameter, and the PEXT versions (2 tests plus a table-size test) run
  only with `--features pext`, in a new CI job.
- **M9.3 (not merged):** a 64-square board array next to the bitboards,
  so "which piece is on this square?" is one lookup (PR #56, closed). The
  search was unchanged (43,653,997 bench nodes), but next to `dev`, averages
  of 10 runs: `bench` 12.6 M (±12.1 %) → 7.3 M (±4.9 %) nodes/s, −42 %;
  `perft 6` 49.1 M (±2.0 %) → 26.1 M (±8.3 %), −47 %. Counting
  instructions with Valgrind (`perft 4`) showed why: `make_move` did about
  25 % less work, as hoped, but `Position` grew from 128 to 192 bytes, and
  above 128 bytes the compiler copies it with a call to `memcpy` instead of
  a few inline moves, on every move (copy-make, D12). That call cost more
  than the lookup saved. Hence D32 (keep `Position` within 128 bytes) and
  the board array's place in "Later", next to make/unmake. No row, since
  the build was not merged.
- **M9.4 (the lazy legality check):** the search checks a move's legality as it makes it, instead of
  filtering the whole move list first (`legal_moves`) and then making each
  kept move again to search it. Each searched move is now made once, and
  moves after a cutoff are never checked. The search is unchanged: 43,653,997
  bench nodes, same moves, and a new test pins scores, best moves and node
  counts. Next to `dev`, averages of 10 runs: `bench` 13.2 M (±5.1 %) →
  27.2 M (±5.8 %) nodes/s, +105 %. `perft 6` 45.8 M (±10.1 %) → 45.8 M
  (±10.6 %), +0.1 %: unchanged within noise, as expected, since perft still
  uses `legal_moves`. Memory is unchanged at 2.7 MB (`Position` is no bigger,
  D32).
- **M9.5 (not merged):** a fixed-size `MoveList` (256 moves and a count, 520
  bytes, on the stack) instead of a `Vec` per position (PR #60, closed).
  Same search (43,653,997 bench nodes), but no gain: next to `dev`, averages
  of 10 runs, `bench` 27.7 M (±2.1 %) → 27.0 M (±1.5 %) nodes/s, −2.5 %;
  `perft 6` 46.5 M (±10.4 %) → 46.1 M (±5.7 %), −0.9 %, both within noise.
  Valgrind on `bench 4` showed why: in `dev`, `malloc` and `free` were only
  1.6 % of the instructions (glibc recycles freed blocks cheaply), and the
  `MoveList` spent 1.0 % copying itself when returned and 0.6 % zero-filling
  its array (no `unsafe`, so no uninitialised memory); 1.4 % fewer
  instructions in total. Most of the time is in `make_move` (32 %) and in
  the search and evaluation (40 %). M9.6, the smaller remaining
  allocations, was dropped for the same reason. No row, since the build was
  not merged.
- **M9: performance, `v0.5.0`:** the milestone as a whole, measured next to
  `v0.4.0` in one session (averages of 10 runs): `bench` 9.27 M (±1.9 %) →
  22.92 M (±2.6 %) nodes/s, **+147 %** (2.47×), with the same 43,653,997
  nodes; `perft 6` 32.7 M (±2.2 %) → 40.5 M (±1.8 %), **+24 %**. The gains
  come from M9.1 (magic bitboards: `bench` +16.5 %, `perft 6` +18.4 %) and
  M9.4 (lazy legality check: `bench` about 2×, perft unchanged, since perft
  still lists every legal move); M9.2 (PEXT, opt-in) measured no different
  from magic. Two experiments were not merged and are recorded above:
  M9.3 (board array, −42 %: `Position` grew past 128 bytes, D32) and M9.5
  (fixed-size move list, no gain: allocation was 1.6 % of the work); M9.6
  was dropped and M9.7 (transposition table) moved to the search
  milestones. Every released version in the same session (5 runs each):
  `perft 6` v0.2.0 30.2 M, v0.3.0 31.6 M, v0.4.0 30.8 M, v0.5.0 35.5 M
  (±13 %, noisy; the 10-run figure above is the one to quote); `bench`
  v0.3.0 8.97 M, v0.4.0 8.69 M, v0.5.0 21.46 M, all with the same node
  count. Strength: the search is unchanged, so no match. The binary is the
  same size; peak memory grew from 2.2 MB to 2.7 MB with the 707 KB magic
  table. `unsafe` 0 → 5: the 2 magic lookups and the 3 in the opt-in PEXT
  code (D30). The PR count is the 10 PRs merged since `v0.4.0` (#50–#55,
  #57–#59, #61; #56 and #60 were closed) plus this release PR, docs and
  the Windows build included.
- **POPCNT (D33):** every x86-64 build now uses the POPCNT instruction
  (`.cargo/config.toml`), so `Bitboard::count`, which the material
  evaluation calls for every piece type, is one instruction instead of
  about 15. Official builds therefore need a CPU from about 2008 or later
  (Intel from 2008, AMD from 2007). No engine code changed. The search is
  unchanged (43,653,997 bench nodes, same perft counts), so no match was
  played. Next to `dev` on the same machine, averages of 10 runs: `bench`
  27.4 M (±2.2 %) → 29.2 M (±3.1 %) nodes/s, +6.6 %; `perft 6` 47.3 M
  (±6.1 %) → 46.9 M (±7.8 %), −0.8 %, unchanged within noise, as expected,
  since perft counts no bits. Instructions counted with Valgrind
  (cachegrind), which cloud noise doesn't affect: `bench 4` 2,098,028,739 →
  1,813,739,353 (−13.6 %); `perft 5` 1,632,401,466 → 1,632,401,334 (the
  same). The time gain is smaller than the instruction saving, probably
  because the software bit count's simple instructions run several at once.
  The release binary has
  12 `popcnt` instructions (0 before). Size and memory are unchanged.
- **S1.1: iterative deepening:** the search goes 1, 2, … half-moves deep up
  to the depth asked for, trying the previous round's best move first at
  the root, and `go` prints an `info` line per depth with the principal
  variation. The moves and scores are the same as before: for all 49 bench
  positions at depths 4 and 5, with seeds 1, 42 and 12345, `dev` and this
  build sent the same `bestmove` and final score (294 of 294), and a test
  compares iterative deepening with one direct search on ten positions,
  depths 1 to 4, five seeds each. The extra rounds cost about 9 % more
  positions (depths 1–4 of `bench` visit 3.7 M positions, depth 5 alone
  43.7 M), but searching the previous best move first saves about as much,
  so `bench` now visits 42,621,456 positions, 2.4 % fewer. Next to `dev`,
  averages of 10 runs: `bench` 28.3 M (±9.3 %) → 28.7 M (±4.3 %) nodes/s
  (+1.3 %; a first run gave +4.1 %), that is 1.54 s → 1.49 s for the whole
  `bench`; `perft 6` 47.1 M → 45.7 M (−3.0 %, noise: move generation is
  untouched, perft counts unchanged). Strength −7 ± 40 Elo against
  `v0.5.0` (200 games: 64 wins, 68 losses, 68 draws), 0 within the margin,
  as expected for the same moves; the games still differ because ties are
  picked at random with a fresh seed. The binary grew by 14 KB
  (506.6 → 520.7 KB next to `dev` on this machine), from writing the
  principal variation. The test-code jump since the POPCNT row includes
  the command-line tests merged without a row of their own.
- **S1.2: transposition table:** a 16 MB table (`Hash`, D31) remembers each
  searched position's score, depth, kind of score and best move; the search
  returns a remembered score when it is deep enough and decides the
  question, and otherwise searches the remembered move first. New options
  `Hash`, `Clear Hash`, `KeepHash` and `RandomTies` (D34). **Nodes per
  second fall by about a third, but time is what counts** (D31): each
  position costs more (a lookup, a store, and memory that isn't in the
  cache), and far fewer positions are needed. Same build, `bench` (depth 5)
  with `Hash` 16 against `Hash` 0, averages of 10 runs taking turns:
  12,461,412 positions in 0.60 s against 42,621,456 in 1.50 s (−71 %
  positions, −60 % time, 2.5 times as fast). About 60 ms of the 0.60 s is
  `bench` emptying the 16 MB table before each of its 49 positions (a game
  empties it only at `ucinewgame`). At depth 6 (step 3's default), 4 runs
  each: 96,431,076 positions in 5.0 s against 434,468,735 in 16.0 s (3.2
  times as fast). `Hash` 0 gives exactly S1.1's 42,621,456. Next to `dev`
  with `scripts/measure.py --old origin/dev`: `bench` 27.5 M (±8.8 %) → 19.0
  M (±6.8 %) nodes/s, that is 1.55 s → 0.66 s for the whole `bench`; `perft
  6` 46.8 M → 48.7 M (+4.0 %, noise: move generation is untouched). Peak
  memory 2.7 → 18.6 MB, the 16 MB table. Results: for the 49 bench
  positions with seed 1, `Hash` 16 and `Hash` 0 send the same `bestmove` and
  score at depths 4, 5 and 6 (147 of 147); with seed 2 also 49 of 49 at
  depth 5, and with seed 3 48 of 49: in `7k/3p2pp/4q3/8/4Q3/5Kp1/P6b/8 w`
  both score −630, but the table plays Qf4 instead of Qd4, because a stored
  result changed which moves tie for best. Strength +33 ± 38 Elo against
  `v0.5.0` (200 games: 77 wins, 58 losses, 65 draws), 0 within the margin;
  at the same depth few moves change, though deeper results kept from the
  previous move may help a little.

- **S1.3: depth 6:** `go` and `bench` both search 6 half-moves by default
  (D34), where it was 4 and 5; the code change is two constants. **`bench`
  now runs at depth 6, so its node count is the new reference: 96,431,076
  positions** (with the default 16 MB table; 434,468,735 with `Hash` 0), in
  4.6–5.3 s on this machine. Ignored tests pin both numbers. Speed is
  therefore not comparable with the rows above: next to `dev`
  (`measure.py --old origin/dev`), the old build ran depth 5 and the new one
  depth 6, 18.9 M (±11.7 %) → 18.6 M (±9.2 %) nodes/s, about the same, with
  a different node count; `perft 6` 45.5 M → 45.0 M, unchanged. Time per
  move, `bench` total time divided by its 49 positions, release build, 5
  runs: **about 106 ms at depth 6** (5.2 s in all), against **about 2.7 ms
  for `v0.5.0` at its default depth 4** (131 ms in all, 3,388,479 positions).
  `cargo test` (debug, build already done) took 4.1 to 4.5 s after and 5.2
  to 5.6 s before (two runs each): no slower, since no test searched at the
  default depth except trivial positions; the new default-depth test only
  checks the two constants. Strength: **+387 ± 58 Elo** for this build at its default depth 6
  against `v0.5.0` at its default depth 4 (200 games at 10 s + 0.1 s from the
  usual book, played by the coordinator session on commit 08c0ed5: 165 wins,
  4 losses, 31 draws, 180.5 of 200 points, 90.25 %). All 200 games ended
  normally, with no loss on time: the engine ignores the clock, and depth 6
  took about 0.1 s a move. `scripts/match.py` needed no change, since
  fastchess gives both engines only a clock and each answers with its own
  default depth.
- **S1: search, `v0.6.0`:** the milestone as a whole, measured next to
  `v0.5.0` on the same machine (`measure.py --old v0.5.0`, averages of 10
  runs). `bench` is now depth 6 and `v0.5.0`'s is depth 5, so **nodes per
  second compare only roughly**: 25.2 M (±11.1 %) → 18.6 M (±9.3 %), with
  43,653,997 positions before and 96,431,076 now. The whole `bench` takes
  about 1.7 s for `v0.5.0` (43.65 M / 25.2 M) and 4.7–5.4 s now (three
  timed runs 4.7, 4.7, 4.8 s; the run that printed 5,388 ms was another).
  `perft 6` 45.3 M (±10.9 %) → 43.9 M (±14.5 %), −2.9 %: noise, move
  generation is unchanged. Strength: the S1.3 match is this same engine
  code, so its **+387 ± 58 Elo** against `v0.5.0` (depth 6 against its
  depth 4; 200 games: 165 wins, 4 losses, 31 draws, no loss on time) is
  this row's figure; fastchess isn't installed in the session that built
  the release, so the match was not played again. What S1 did, from the rows
  above: iterative deepening plays the same moves as `v0.5.0` (294 of 294),
  its ~9 % extra rounds repaid by searching the previous best move first;
  the transposition table cut `bench` at depth 5 from 42.6 M to 12.5 M
  positions (−71 %) and the time by 60 % (depth 6: 434 M → 96 M positions,
  16 s → 5 s); depth 6 costs about 0.1 s a move; POPCNT (before S1) gave
  +6.6 % `bench` for −13.6 % instructions. Peak memory grew 2.7 → 18.7 MB
  (the 16 MB table) and the binary 495 → 527 KB. The PR count is the 8 PRs
  merged since `v0.5.0` (#64–#71) plus this release PR; `unsafe` is
  unchanged at 5.
- **S2.1: MVV-LVA:** after the table's move, captures are searched first,
  the most valuable victim first and, among equal victims, the least
  valuable attacker first; quiet moves follow in generation order. Only the
  order changes: on the 49 `bench` positions, depth 5 with `Hash 0` gives
  the same score and best move in all 49, and depth 6 with the table also
  gives the same in all 49. Next to `dev`: `bench` (depth 6, `Hash` 16)
  96,431,076 → 16,500,601 nodes (−83 %) and, in single runs, about 5.0 s →
  1.6 s; with `Hash 0`, 434,468,735 → 26,349,738 nodes and 15.5 s → 2.0 s.
  Nodes per second (averages of 10 runs) fall, 20.9 M ±1.9 % → 10.8 M
  ±3.7 %, because the captures' pieces are now looked up, but there are far
  fewer nodes, so the time is what counts. Only the captures are looked up
  and sorted (a first version keyed every move and was slower, 8.8 M, and
  could not hold a pseudo-legal list of more than 218 moves; a test pins
  that). No match: the same
  moves are played (all 49 positions agreed even with the table), so the
  Elo is 0 by construction. Perft is not run, as
  move generation is unchanged. Pinned node counts in the tests changed
  (both search tests; the moves and scores did not).
- **S2.2: quiescence search:** at depth 0 the search stands pat on the
  evaluation and then plays out every capture and queen promotion, in
  MVV-LVA order, with no depth limit (D35). The plain textbook version: no
  check handling, mate or stalemate detection, table or repetition check
  inside it, and it always prunes, even with `AlphaBeta` off. Next to `dev`
  (S2.1, which searches exactly as `Quiescence` off: 16,500,601 nodes),
  averages of 10 runs: `bench` (depth 6, `Hash` 16) goes from 16,500,601
  nodes at 11.2 M/s (±5.3 %), about 1.5 s, to 73,652,489 nodes at 11.1 M/s
  (±6.6 %), about 6.6 s; about 0.135 s per position, well under the 0.5 s
  per move that would make depth 6 too slow, so depth 6 stays. Two
  artificial positions packed with pieces (37 and 38 of the 49) take 53 M
  of the 73.7 M nodes. With `Hash 0`, 268,031,385 nodes (single run,
  43 s). A first version that also searched every reply to a check went to
  560 M nodes and was dropped. **Experiment:** a dedicated
  `pseudo_legal_captures` generator, instead of generating every move and
  filtering, gives the same moves in the same order (tested on every
  position up to two moves below the bench and perft positions), so the
  same nodes, and cuts `bench` from 10.89 s (±6.2 %) to 7.09 s (±14.4 %),
  −35 % (10 alternating runs each); it is kept. Perft 6 is
  48.9 M → 47.6 M/s (±9.4 %), within noise: the full generator is
  unchanged. Strength: +217 ± 51 Elo against S2.1 (`dev` at f143eb2),
  200 games at 10 s + 0.1 s: 141 wins, 30 losses, 29 draws, no time
  losses. Line
  counts come from a fresh `tokei` 15.0, which counts differently from the
  earlier rows' version: run on both trees, it counts 5,453 code lines in
  `src/` on `dev` and 5,742 here (+289), so the drop in engine lines is the
  tool's. The two ignored `bench` tests still pinned the counts from before
  S2.1; they are updated.

- **S2: quiescence search, `v0.7.0`:** the milestone as a whole, measured
  next to `v0.6.0` on the same machine (`measure.py --old v0.6.0 --perft`,
  averages of 10 runs). `bench` (depth 6) goes from 96,431,076 to
  73,652,489 positions, but the speed falls from 19.7 M (±2.0 %) to
  11.5 M (±2.3 %) nodes/s (−41.5 %), so the whole `bench` takes about 6.4 s
  instead of 4.9 s. It is slower because quiescence search looks at more
  positions at the end of every line and each one costs more (captures
  generated and sorted); the nodes per second do not measure strength here.
  What counts is the match. `perft 6` 46.8 M (±7.7 %) → 48.1 M (±7.3 %),
  +2.7 %: noise, the full generator is unchanged (the captures-only one is
  new). Strength against `v0.6.0`: **+241 ± 49 Elo** (200 games at 10 s + 0.1 s, `noob_3moves_500.epd`, played by the coordinator on `dev` at 14211fe: 142 wins, 22 losses, 36 draws, no time losses); the S2.2 match
  against S2.1 was +217 ± 51 Elo (141 wins, 30 losses, 29 draws). Binary
  527 → 541 KB, peak memory 18.7 MB unchanged (the table), `unsafe`
  unchanged at 5. The PR count is the 4 PRs merged since `v0.6.0` plus this
  release PR. What S2 did, from the rows above: MVV-LVA cut `bench` from
  96 M to 16.5 M positions with the same moves; quiescence search raised it
  to 73.7 M; the captures-only generator is 35 % faster than filtering.

- **S3.1: piece-square tables (D36):** the Simplified Evaluation Function's
  tables, computed from scratch in `evaluate`; option `PieceSquareTables`
  (on by default). Next to `v0.7.0` on the same machine, averages of 10 runs:
  `bench` (depth 6, `Hash` 16) goes from 73,652,489 nodes at 11.8 M/s
  (±2.0 %), about 6.3 s, to 130,517,579 nodes at 10.4 M/s (±4.3 %), about
  12.5 s: the time is about doubled (×2.00), 1.8 times the nodes at 11 % less
  speed. The nodes go up because the evaluation now tells moves apart, so the
  search finds fewer cut-offs and quiescence visits more captures; the speed
  drops because each evaluation walks every piece. About 0.255 s per
  position, under the 0.5 s per move that would make depth 6 too slow, so
  depth 6 stays. With the option off, `bench` 6 still gives exactly
  73,652,489 nodes (the material-only pins keep running with it off).
  Perft is not run: move generation is unchanged. Strength against
  `v0.7.0`: **+636 ± 198 Elo** (200 games at 10 s + 0.1 s,
  `noob_3moves_500.epd`, played by the coordinator on `dev` at 79bfa86: 194
  wins, 4 losses, 2 draws, 97.5 %, no time losses). At a score this lopsided
  the Elo figure is very imprecise; the score is the reliable part. The
  tables were typed from memory, since the sandbox could not reach the wiki
  page; the coordinator then checked all seven against the Simplified
  Evaluation Function and they match.
- **S4.1: interruptible search (D37):** the search can stop early, still on
  one thread: `go nodes N` and `go movetime MS`, and a shared flag that S4
  step 2's `stop` will set. Every 2,048 nodes (or exactly at the node
  limit) it checks its limits; an interrupted depth is thrown away and the
  last completed one answers. Without limits nothing changes: `bench` 6
  still gives exactly 130,517,579 nodes. Next to `dev` (S3.1) on the same
  machine, averages of 10 runs: 6.88 M/s (±6.1 %) → 6.80 M/s (±7.3 %),
  −1.3 %, well inside the run-to-run spread, so the check costs nothing
  measurable. This machine was slower than at S3.1 (10.4 M/s then), which is
  why the column dropped. No match: the moves are the same as S3.1's at
  depth 6. Perft is not run: move generation is unchanged. The release build
  time (9.9 s) varies with the machine's load.
- **S4.2: search thread (D37):** `go` runs the search on its own thread,
  which gets copies of the position, history and settings and borrows the
  transposition table and the random number generator until it ends.
  `isready` answers at once, `stop` and `quit` stop the search and wait for
  its `bestmove`, `go infinite` searches until `stop`, and every other
  command waits for the search (after `go infinite`, stops it first).
  `bench` doesn't use the thread and its search is unchanged: 130,517,579
  nodes. Next to `dev` (S4.1) on the same machine, averages of 10 runs:
  6.59 M/s (±7.5 %) → 6.40 M/s (±11.9 %), −2.8 %, inside the run-to-run
  spread; the code `bench` runs didn't change. The binary grows by 24 KB
  (thread and lock code from the standard library). No match: the moves
  are the same as S4.1's.
- **S4.3: time management:** `go` reads `wtime`, `btime`, `winc`, `binc`
  and `movestogo`. The side to move's time, less `Move Overhead` (a new
  option, 50 ms), is shared over `movestogo` moves (30 if not given), plus
  three quarters of the increment: the soft limit, checked after each
  finished depth. The hard limit is three times that, at most a quarter of
  the time left; neither goes below 1 ms. `bench` doesn't use the clock:
  130,517,579 nodes. Next to `dev` (S4.2) on the same machine, averages of
  10 runs: 7.15 M/s (±4.6 %) → 7.01 M/s (±5.0 %), −2.0 %, inside the spread.
  On the real binary after 1. e4 e5: with 10 s each it answers after depth
  7 at about 0.5 s; with 10 s + 1 s it reaches depth 7 and is cut at the
  2.5 s hard limit; with 0.1 s it answers in 3 ms. Strength is measured at
  the release, v0.7.1 against v0.7.0, at equal time.
- **S3 + S4, `v0.7.1`:** the two milestones as a whole, released together.
  Against `v0.7.0` at 10 s + 0.1 s a move: 198 wins, 1 loss, 1 draw in 200
  games (99.25 %); fastchess's Elo estimate (+849) has no usable error bar
  at that score. `v0.7.0` ignores the clock and always searches 6
  half-moves, so this is the practical comparison: a real game on a real
  clock. `bench` 6: 73,652,489 → 130,517,579 nodes, from the piece-square
  tables (fewer tied scores, fewer cut-offs). Next to `v0.7.0` on the same
  machine, averages of 10 runs: 9.39 M/s (±5.6 %) → 8.63 M/s (±7.2 %),
  −8.1 %, the cost of the table lookups in the evaluation. Perft not run:
  move generation is unchanged since `v0.7.0`.

- **T1.2: Rust 2024 and pinned toolchain:** `edition = "2024"` and Rust
  1.100.1 (previous rows: 1.97.0). The node count is unchanged
  (130,517,579), so the search is the same. Next to `v0.7.1` on the same
  machine, averages of 10 runs: 9.86 M/s (±6.1 %) → 10.05 M/s (±7.0 %),
  +1.8 %, within the noise (an earlier run of the same comparison gave
  +3.2 %). Perft 6: 44.0 M/s → 45.4 M/s (+3.3 %, ±13 %). The old build was
  compiled by the 1.97.0 that the container has by default, so the
  comparison includes the compiler change. The binary is 6 KB smaller. Test
  code lines went from 3,954 to 3,952: rustfmt's 2024 style joins a few
  lines. Strength not measured: same search.
- **T1, `v0.7.2`:** the milestone as a whole (steps 1 and 2; SPRT and
  the author's PC moved to Later). Next to `v0.7.1` on the same machine,
  averages of 10 runs: `bench` 8.10 M/s (±8.6 %) → 8.23 M/s (±6.9 %),
  +1.6 %, and `perft 6` 40.2 M/s → 40.2 M/s, both inside the spread. The
  node count is unchanged, so no match. This machine was slower than at
  T1.2, which is why the columns dropped.

- **M10.1: move list on the stack:** a `MoveList` (256 moves, 4 bytes each:
  the move and its ordering key; 1 KiB on the stack) replaces the `Vec` per
  position, and each capture's MVV-LVA key is worked out once and the
  captures are insertion-sorted by it (stable, so the order is unchanged).
  Next to `origin/dev` on the same machine, averages of 10 runs: `bench`
  10.67 M/s (±2.8 %) → 11.11 M/s (±4.0 %), **+4.1 %**, and `perft 6`
  47.6 M/s (±5.2 %) → 46.5 M/s (±9.9 %), −2.4 %, inside the spread. The
  node count is unchanged (130,517,579). Under 5 %, so it was checked on
  the author's PC (Windows, 10 cores), `bench` 6 against `dev` (7649fbd),
  10 runs each, alternating: 17.01 s (±3 %) → 13.48 s (±2 %), time −21 %,
  speed **+26 %**; every run of the new build beat every run of the old.
  The gap to the cloud figure is most likely Windows' heap allocator,
  which is much slower than Linux's, so removing an allocation per
  position pays off far more there (and the release exe is for Windows).
  A first version that zeroed the array gave no gain at all (−0.3 %
  `bench`); leaving the unused entries uninitialised (`MaybeUninit`, two
  small `unsafe` slices) is what made the difference; D30 now allows them
  (2026-12-19). A push past 256 moves panics in every build.
  The machine ran faster for this row than for the T1 row, so compare with
  the figures above, not with that row.
- **M10.2: one copy per move:** `Position::make_move_into(m, &mut out)` and
  `make_move_if_legal_into` write the new position straight into a slot the
  caller owns; `search`, `quiescence` and `legal_moves` keep one slot per
  node for all its moves. No new `unsafe`; `make_move` and
  `make_move_if_legal` keep their signatures. Read from the release
  assembly (no `perf` here): a legal move in quiescence cost about three
  128-byte copies (one inside `make_move`, two around the call: the return
  value, then the `Option`); with `#[inline(always)]` alone it cost four, so
  that was not used. Now one per move, plus one per node for the slot.
  Same moves: `bench` 6 still gives 130,517,579 nodes, perft counts
  unchanged. Next to `origin/dev` on the same machine, averages of 10 runs:
  `bench` 11.15 M (±4.4 %) → 11.64 M (±5.1 %) nodes/s, **+4.4 %**; `perft 6`
  49.9 M (±5.8 %) → 50.9 M (±10.0 %), +2.0 %, inside the spread. Under 5 %,
  so it was checked on the author's PC (Windows), `bench` 6 against `dev`
  (2bd5593), 10 runs each, alternating: 13.76 s (±1.9 %) → 13.15 s
  (±1.7 %), **+4.7 %** speed; every run of the new build beat every run of
  the old.
- **S6.1: null-move pruning:** at depth 3 or more, when the evaluation
  already reaches `beta`, the side to move passes (`Position::pass_turn`)
  and a search shallower by R = 2 + depth / 4, with a zero window, decides
  whether even that holds; if so, the position is cut off at `beta`. Not in
  check, not with only king and pawns (zugzwang), not twice in a row, never
  at the root. The `NullMove` option (on by default) turns it off, and then
  the search is exactly as before (`bench` 6: 130,517,579). With it on,
  `bench` 6 gives 123,483,763 nodes, only −5 %, because one position (37,
  many pieces attacking each other) is 85 % of `bench` and is almost all
  quiescence; the other 48 positions go from 20.3 M to 12.0 M nodes
  (−41 %), and a quiet endgame in the tests needs a quarter of the nodes
  for the same move. Next to `origin/dev` on the same machine, averages of
  10 runs: `bench` 11.23 M (±8.0 %) → 12.14 M (±4.0 %) nodes/s, time
  11.6 s → 10.2 s (−12 %); `perft 6` 48.8 M → 47.2 M, −3.3 %, inside the
  spread (no move-generation change). Match against `v0.7.2`, 200 games at
  10+0.1: 114 wins, 41 losses, 45 draws, **+133 ± 43 Elo**. The line counts
  were taken with tokei 15, newly installed on this machine, which may
  count a little differently from the earlier rows.

## How each column is measured

**What a task measures** (2026-12-16, to keep sessions short):

- `bench` speed and time, as below: always, since it is the engine's speed.
- `perft` speed: only when the change touches move generation or the
  position. The slow `--ignored` tests (deep perft, `bench` node counts)
  run in CI on every pull request (T1.1), so they are not run by hand.
- A 200-game match: only when the change can make the engine play
  different moves. A change that keeps `bench`'s node count identical
  plays the same moves, so its Elo is 0 by construction.
- Tests, clippy, size and memory (`measure.py`'s remaining columns): once,
  at the end of the pull request.
- No Valgrind instruction counts: decisions rest on real timings (the
  averages of 10 runs), not on simulated ones.

`python3 scripts/measure.py "<row label>" --elo` measures every column below
and prints both rows; `--write` adds them to the tables. Run it once the
milestone's last pull request is merged, so the PR count includes it.

- **Speed:** `bench` (roadmap M5) searches a fixed set of positions to a fixed
  depth and reports nodes per second. The total node count is noted too: it
  only changes when search behaviour changes. The average of 10 runs (best
  of three up to M7; changed 2026-12-15, since speeds vary by several percent
  from run to run in the cloud). Speeds from different machines don't
  compare, so `measure.py` also benches the previous row's build on the same
  machine, the two builds taking turns, and prints the change and each
  build's run-to-run spread.
- **Move generation:** raw move-generation speed, apart from the search:
  start-position `perft 6` (119,060,324 leaves) in the UCI loop, the average
  of 10 runs (best of three up to M7), nodes per second as `perft` prints
  them, compared with the previous row's build in the same way as Speed. Perft counts the last
  half-move without playing it and evaluates nothing, so this is always
  faster than `bench`; when it stays flat while `bench` drops, the search
  costs more per node, not the move generator. `v0.1.0` to M2 couldn't
  generate every move, hence "–". The M3 and M4 values are depths 1 to 6
  added together (124 M nodes), nearly the same workload; M5's was measured
  next to `v0.2.0`, which ran at the same 40 M/s on that machine. From
  2026-12-16 it is measured only when move-generation code changed since
  the previous row's build (`src/movegen`, `src/position`, `src/types`,
  `Cargo.toml`, `.cargo`; `measure.py` checks with git, `--perft` forces
  it); otherwise the column reads "not run", since perft can't have changed.
- **Strength:** `scripts/match.py --old <previous row's tag>`: a fastchess
  match of the new build against the previous row's build, 200 games at
  10 s + 0.1 s from `books/noob_3moves_500.epd` (500 balanced three-move
  openings sampled from Stockfish's `noob_3moves` book), each opening played
  once with each colour. Reported as Elo ± error margin (95%).
- **Release binary:** size of `target/release/drochess` from `cargo build --release`,
  as built and after `strip`.
- **Peak memory:** maximum resident set size (RSS) of the engine process, read
  from the operating system when it exits (`wait4` / `ru_maxrss`), during `bench`
  once it exists. Don't measure through a Python wrapper: that reports Python's
  own memory, about 12 MB.

- **PRs:** pull requests merged into `dev` for that milestone.
- **Engine and test code lines:** lines of Rust code, without comments or
  blank lines, counted with [`tokei`](https://github.com/XAMPPRocky/tokei).
  Test code is `tests/` plus every `#[cfg(test)]` module in `src/` (from that
  line to the end of the file); everything else in `src/` is engine code.
- **Comment lines:** comment lines in the engine code, from the same `tokei`
  run. `tokei` counts doc comments (`///`, `//!`) as code, so this column
  holds plain `//` comments only, and the engine code lines include the doc
  comments (196 of the 2,013 at M4).
- **Tests passing:** the sum of the `N passed` lines of `cargo test`, unit,
  integration and doc tests together.
- **Clippy warnings:** distinct warnings from `cargo clippy --all-targets`,
  counted once each even when several targets (lib, bin, tests) report the
  same one. Clippy's default lints only, as in CI.
- **Panic sites:** occurrences of `.unwrap()`, `.expect(`, `panic!`,
  `unreachable!`, `todo!` and `unimplemented!` in engine code. A panic is
  for internal bugs only; outside input gets an `Option` or `Result`.
- **`unsafe`:** occurrences of the `unsafe` keyword in engine code (the PEXT
  intrinsic until M3 removed it).
- **Dependencies:** distinct crates in `cargo tree -e normal`, direct and
  indirect, not counting `drochess` itself. Build and dev dependencies
  are not counted.
- **Release build:** wall-clock time of `cargo build --release` after
  `cargo clean`, with crates already downloaded. Median of three runs up to
  S1; one run from 2026-12-16, since the column changes little and three
  clean builds cost a minute per measurement.

## Why the binary and memory numbers are what they are

- **Baseline:** an empty Rust program built with the same release profile is
  368 KB (299 KB stripped) and peaks at 2.0 MB. Almost all of that is Rust's
  standard library (formatting, panics, I/O), which is linked into every
  binary, plus the dynamically loaded C library.
- **Binary size:** our own code is the difference from that baseline, about
  23 KB at M2, 36 KB at M3, which added move generation, `make_move` and
  perft, and 89 KB at M4. M4's 53 KB jump comes from reading standard input
  and writing text (more of the standard library's I/O and formatting gets
  linked in), the timer behind `perft`'s speed line, and `fastrand`. The drop from 432 KB at M1 comes from removing `rand` and
  `once_cell`: the Zobrist keys are now computed at compile time and stored
  as about 6 KB of constant data.
- **Peak memory:** 2.0 MB is the process baseline (the loaded program, the C
  library and the stack). A `Position` is under 150 bytes, and there is no
  search or transposition table yet, so the engine itself adds nothing
  measurable. Expect this to grow at M6, when a search runs, and later with
  a transposition table, whose size is set as an option.
- **Speed:** 0 before M5, which added `bench`; the move-generation column
  shows perft speed from M3 on. Perft counts the last ply without playing
  it ("bulk counting"), so search visits fewer nodes per second. What we expect
  to matter once `bench` runs, in rough order:
  - the legality check (D11): every pseudo-legal move is played on a copy
    just to see whether the king is left in check; fully legal generation
    (pins and a check mask) would skip that
  - `get_piece_at_square` scanning 12 bitboards on every move, which a
    64-square piece array would make a single lookup
  - copy-make (D12): a `Position` is about 130 bytes, so copying it per move
    is cheap, but make/unmake in place could replace it if profiling says so
  - slider attacks by ray-walking (D14), which magic bitboards or PEXT would
    replace
  - a `Vec` allocated for every move list (D15), which a fixed-size list
    would replace

## Machine

Numbers are only comparable when measured on the same machine. The rows above:
Linux x86_64 cloud container with 4 cores, rustc 1.97.0 (1.100.1 from the T1.2 row on, the version pinned in `rust-toolchain.toml`), the release profile from `Cargo.toml`.
