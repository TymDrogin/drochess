# Design decisions

Decisions agreed in the planning session of December 2026, before any rework of
the hand-written engine (tagged `v0.1.0`). Each entry says what was chosen and
why. When a decision changes, edit its entry and add the date and the reason,
rather than deleting it.

## Goal and scope

| # | Decision | Why |
|---|---|---|
| D1 | **"Done" means the engine plays complete legal games**: in the console and in a UCI GUI. No strength target. | First make it work; strength is a separate, later goal. Changed 2026-12-15: Lichess taken out of the definition (it is postponed, D3). With M0–M7 finished the engine counts as done, and the work turns to improving it. |
| D2 | **Standard chess only.** No Chess960 or other variants. Castling squares stay hard-coded. | Not planned; keeps castling simple. |
| D3 | **Lichess is postponed.** When it comes, it goes through the official `lichess-bot` bridge in front of our UCI engine. | No Lichess code in Rust; connect only once everything is tested. Changed 2026-12-15: postponed by the author (was "Lichess comes last", roadmap M8), so that the work can go into improving the engine first. The Windows `drochess.exe` build, done for M8, stays. |

## Project structure

| # | Decision | Why |
|---|---|---|
| D4 | **All logic lives in the library** (`lib.rs`). `main.rs` is a thin entry point that only uses `drochess::…`. | `main.rs` currently re-declares the modules, so they compile twice and the types don't match. Tests and benchmarks need the library. |
| D5 | **A new `types` module** holds `Square`, `Bitboard`, `PieceType`, `Side` and `Move`. | The basic vocabulary types get one home, and dependencies go one way: `types → position → movegen → search → uci`. Changed 2026-12-14: board geometry (`types::geometry`), the attack tables (`types::attacks`) and ray-walking slider attacks (`types::sliders`) moved here from `movegen`, because `position` needs them too and the dependencies must stay one-way. |
| D6 | **`Gamestate` is renamed `Position`**, and the module `position`. It holds `Board`, `CastlingRights`, Zobrist hashing and FEN. | Standard chess-programming name; FEN is how a position is created and saved. |
| D7 | **FEN becomes `Position::from_fen(&str) -> Result<…>` and `Position::to_fen()`.** Each `Display` implementation lives next to the type it displays. | `to_fen` enables round-trip tests and the UCI `position` command. |
| D8 | **`Bitboard` is a newtype**, `#[repr(transparent)] struct Bitboard(u64)`, with inlined operators, an iterator over set squares and `pop_lsb`. | Type safety at no runtime cost. Precomputed tables use raw `u64` inside their `const fn` generators, because operator traits can't run at compile time on stable Rust. |
| D9 | **`utils` stays small.** Bit helpers go on `Bitboard`; empty files are deleted. | Avoid a catch-all drawer module. |
| D10 | **The placeholder `engine` module is replaced** by `search` and `uci` modules when their milestones arrive. Fast configuration switching (the original intent of `EngineBuilder`) is covered by D16. | No speculative placeholders. |

## Rules and move generation

| # | Decision | Why |
|---|---|---|
| D11 | **Pseudo-legal generation plus a legality filter**: make each move and drop it if our king is left in check. Castling also checks that the king isn't in check and doesn't cross an attacked square. | Simplest to get right. A fully legal generator (pins and check masks) is a possible later optimisation. |
| D12 | **Copy-make**: `Position` is `Copy`; a move is applied to a copy. | No undo code, so fewer bugs. Make/unmake in place can come later if profiling shows it matters. |
| D13 | **En passant is stored as `Option<Square>`**, the square a pawn would capture onto. | Pawn capture generation needs that square; clearer than a file mask. |
| D14 | **Slider attacks use ray-walking** (the existing `calculate_*_attacks`, fixed), behind `rook_attacks(sq, occ)` / `bishop_attacks(sq, occ)`. The unconditional x86 PEXT code is removed. | Obviously correct and portable. Magic bitboards or PEXT come later and are tested against ray-walking. Changed 2026-12-15 (roadmap M9): magic bitboards with published magic numbers become the default, their tables filled at start-up; PEXT is an opt-in build feature, off in official builds, so we can see which is faster; ray-walking stays as the reference in tests. |
| D15 | **Move generation is plain functions**: `pseudo_legal_moves(&Position) -> Vec<Move>` and `legal_moves(&Position) -> Vec<Move>`. | Simplest to use and test. A fixed-size move list is a later optimisation. Changed 2026-12-15 (roadmap M9): the fixed-size move list on the stack comes in M9, replacing the `Vec`. Changed again 2026-12-15: tried in M9.5 and not merged, since it was no faster (allocation was only 1.6% of the work); the `Vec` stays. Changed 2026-12-14: `generate_moves` renamed to `pseudo_legal_moves`, so the name says which kind of moves it returns and search can't call it by mistake (Stockfish and Ethereal also name the kind). |
| D32 | **`Position` stays at 128 bytes or less** while it is copied for every move (D12). Added 2026-12-15. | M9.3 showed that above 128 bytes the compiler stops copying it with a few inline moves and calls `memcpy` instead, on every move: a 192-byte `Position` made the engine about 40% slower. On baseline x86-64 (one build for every PC) the inline limit is 128 bytes. Check the size (`std::mem::size_of::<Position>()`) whenever a field is added. |
| D33 | **Official builds need a CPU from about 2008 or later** (with the POPCNT instruction: Intel from 2008, AMD from 2007). Added 2026-12-16; replaces "one build that runs on any x86-64 PC" (roadmap M9 limits). | A flamegraph of v0.5.0 showed that counting pieces in the evaluation takes about 10% of `bench`, because a build for the oldest x86-64 CPUs (2003) has to count bits in about 15 steps instead of one POPCNT instruction. Switching POPCNT on cut `bench`'s instruction count by 14%. The author chose not to support CPUs older than that. |

## Engine, search and evaluation

| # | Decision | Why |
|---|---|---|
| D16 | **Configuration is an `EngineConfig` struct** with `Default`, set in code and through UCI `setoption`. | Switch configurations fast, including from GUIs, lichess-bot and match tools, without recompiling. |
| D17 | **One standard-input loop** speaking UCI, plus the debug commands `d` (display the board), `perft N`, `bench` and `play` (a console game against the engine). | The standard engine convention, with one code path. |
| D18 | **Search features arrive one at a time**, each measured: negamax → alpha-beta → iterative deepening with time management → quiescence → MVV-LVA capture ordering. Each is a `setoption` toggle where it makes sense. | See what each feature is worth in strength and speed. Changed 2026-12-14: M6 stops after alpha-beta and draw detection, with a fixed search depth; the rest (and piece-square tables, D19) comes after M8, so the search stays simple until the engine is documented and on Lichess. Changed 2026-12-15: with Lichess postponed (D3), these features are the next work, in the roadmap's "Improving the engine". Changed 2026-12-15: they become the search milestones, named S1, S2, …, after M9; the transposition table (D31) joins them. |
| D34 | **S1's options and defaults:** `KeepHash` (on: the transposition table lasts between moves; off: wiped before each move), `RandomTies` (on: a random choice among equally best moves, replayable with `Seed`; off: the first of them) and the `Clear Hash` button are run-time UCI options. After S1, `go` and `bench` search 6 half-moves deep by default. Added 2026-12-16. | Options read once per move cost no speed, so they are run-time options that a GUI can change, not compile-time switches. Depth 6 is a common fixed depth: it took about 0.4 s a move before S1, and S1 makes it cheaper. |
| D35 | **Quiescence search** (roadmap S2): at depth 0 the search "stands pat" on the evaluation and then searches every capture and queen promotion, ordered by MVV-LVA (most valuable victim, then least valuable attacker), until the position is quiet. Checks are not searched. A run-time option `Quiescence` (default on) turns it off. Added 2026-12-16. | Scoring in the middle of an exchange makes the engine "win" material it can't keep (the horizon effect, seen in its planned lines). Captures only keeps the extra search small; checks cost much more for little gain at this stage. The option allows before/after comparisons in one build, as D18 asks. |
| D36 | **Piece-square tables** (roadmap S3): the evaluation adds a bonus or penalty for each piece on each square, using the tables of the Simplified Evaluation Function (Tomasz Michniewski; Chess Programming Wiki), which go with the material values already used. The king has a middlegame and an endgame table; the endgame one is used once neither side has a queen, or a side with a queen has at most one minor piece besides it, the same source's rule. Black reads the tables mirrored top to bottom. The score is computed from scratch in `evaluate` (no incremental update for now). A run-time check option `PieceSquareTables` (on by default, like `Quiescence`) turns them off, so the evaluation counts material only, as before. Tested by flipping the board (colours swapped, mirrored): the evaluation must not change. Added 2026-12-17. | Material-only play is aimless (D19). Known, simple tables are easy to check and fit the existing piece values. An on/off switch, like `Quiescence`, allows before/after comparisons in one build (D18); the author preferred it to a drop-down. Tapered tables, if they come, decide their own option then. Computing from scratch keeps `Position` within 128 bytes (D32); incremental updates can come in a performance round. |
| D37 | **The search runs on its own thread** (roadmap S4). The main thread keeps reading commands. The search stops on a shared `AtomicBool` flag that the main thread sets (`stop`, `quit`) and that the search checks every 2,048 nodes, together with its node or time limit; an interrupted depth is thrown away and the last completed depth answers. The transposition table is handed to the search thread for one search and handed back when it ends, so only one thread ever uses it and it needs no lock. The search thread prints `info` and `bestmove` itself. During a search, `isready` is answered at once, `stop` and `quit` interrupt it, and every other command waits until it ends. Added 2026-12-17. Changed 2026-12-17 (roadmap S4 step 2): during `go infinite`, every command other than `isready`, `stop` and `quit` acts as `stop` first, since that search never ends by itself and waiting for it would freeze the engine; an engine must never be able to freeze. | GUIs need `stop` and `isready` to answer while the engine thinks (`go infinite`, analysis). An atomic flag is the cheapest signal and the one Stockfish uses; checking it every 2,048 nodes reacts within a fraction of a millisecond. Handing the table over avoids locks, where thread bugs live. Printing from the search keeps today's output code; an event-based design with the UCI side printing can come later. |
| D19 | **Evaluation is material plus piece-square tables.** Tapered (middlegame/endgame) tables may come later. | Material-only play is aimless. Changed 2026-12-14: material only until after M8 (see D18). Changed 2026-12-15: piece-square tables are back in the plan, with the other improvements (see D18). Changed 2026-12-17: the tables and their `PieceSquareTables` option are D36, which replaces the `EvalKind` idea. |
| D31 | **A transposition table** keyed by the Zobrist hash stores searched positions; its size is the UCI option `Hash` (MB, default 16, 0 turns it off). Added 2026-12-15. | The search reaches the same depth with much less work. Judged by time to finish `bench` with and without the table and by a match, not by nodes per second, since it changes the node count. Changed 2026-12-15: moved from M9 (performance) to the search milestones, to come with iterative deepening, which is where it pays off most. Changed 2026-12-16 (roadmap S1): `Hash` goes from 0 to 1024 MB; the table lasts for the whole game and is wiped by `ucinewgame` or the `Clear Hash` button (see D34); a full slot is always replaced by the newest result. |
| D20 | **Draws: threefold repetition (via a history of Zobrist hashes) and the 50-move rule** are scored as 0. | Needed for honest play; depends on independent Zobrist keys. |
| D28 | **Random numbers at run time come from the `fastrand` crate** (seedable, no dependencies of its own); the `Seed` option replays them. Zobrist keys keep their own compile-time xorshift (as in Stockfish), since no crate runs at compile time. Added 2026-12-14. | Don't reinvent a generator many features will need; `rand` would add six crates. |

## Quality and measurement

| # | Decision | Why |
|---|---|---|
| D21 | **Unit tests sit next to the code** (`#[cfg(test)]`). `tests/` holds public-API, FEN round-trip and perft tests. | Rust convention; several bugs are in private internals. |
| D22 | **Perft uses the six standard positions** from the chessprogramming wiki. Shallow depths run in `cargo test`; deep ones are `#[ignore]` and run on demand. | Perft is the definitive test of move generation. |
| D23 | **Every milestone records progress** in `docs/PROGRESS.md`: nodes per second (`bench`), Elo against the previous version (fastchess matches), release binary size and peak memory. The baseline row is `v0.1.0`. | See progress over time. |
| D30 | **`unsafe` only where speed needs it**: the magic-bitboard table lookup and the PEXT intrinsic (roadmap M9). Each `unsafe` block says why it is sound, and the code it speeds up is tested against a safe version. Everything else stays safe Rust. Added 2026-12-15. | The engine has had no `unsafe` since M3; keep it rare and checked, but don't give up the standard speed-ups. |
| D24 | **CI on every pull request**: `cargo build`, `cargo test`, `cargo clippy`, `cargo fmt --check`. Failures block merging. The one-off reformat is its own pull request. | Nothing broken reaches `dev`. |
| D25 | **Stay on Rust edition 2021** for now. | Moving to 2024 is on the TODO list in the roadmap. |

## Workflow and versioning

| # | Decision | Why |
|---|---|---|
| D26 | **One task = one `task/<name>` branch in its own git worktree** (`.claude/worktrees/<name>`). The branch is pushed and opened as a pull request into `dev`. The author reviews and merges it on GitHub. | Every change is reviewed and isolated, and can be thrown away cheaply. |
| D27 | **`v0.1.0` marks the engine as written by hand** by its author, before the rework (GitHub release `v0.1.0`). Later milestones bump the version. | Remember the original and see the progress. Changed 2026-12-17: versions go up in smaller steps; the S3 and S4 release is `v0.7.1` (not `v0.8.0`) and the tests-and-tooling milestone T1 is `v0.7.2`. |

## Documentation

| # | Decision | Why |
|---|---|---|
| D29 | **Complete documentation is written in its own milestone, before Lichess** (roadmap M7): API docs (`///` and `cargo doc`), an architecture guide and a user guide. The API docs are published to GitHub Pages. | The design is still changing until the engine plays; documenting it once it has settled avoids rewriting. Added 2026-12-14. Changed 2026-12-14: moved before Lichess (was the final milestone, M8) so the engine is fully documented before it plays in public. Renumbered 2026-12-14 from D28, which was used twice. |
