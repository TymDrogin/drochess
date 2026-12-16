# How Drochess works

This guide explains how the engine is put together, from a single square up to
choosing a move. It is the map; the details of each type and function are in
the [API docs](https://tymdrogin.github.io/drochess/drochess/), and the
reasons behind the choices are in [DECISIONS.md](DECISIONS.md) (D1 to D29).

1. [The modules and how they fit together](#1-the-modules-and-how-they-fit-together)
2. [Squares and bitboards](#2-squares-and-bitboards)
3. [Moves in 16 bits](#3-moves-in-16-bits)
4. [Finding the legal moves](#4-finding-the-legal-moves)
5. [Search and evaluation](#5-search-and-evaluation)

## 1. The modules and how they fit together

The code is in `src/`, one folder or file per module. Each module only uses
the ones to its left:

```text
types → position → movegen → eval → search → uci
                                              ↑
                                    config (settings)
```

| Module | What it holds | Main entry points |
|---|---|---|
| [`types`](https://tymdrogin.github.io/drochess/drochess/types/) | The vocabulary: squares, bitboards, pieces, moves, board geometry, precomputed attack tables | `Square`, `Bitboard`, `Move` |
| [`position`](https://tymdrogin.github.io/drochess/drochess/position/) | One game state, FEN in and out, making a move, the Zobrist hash, draw rules | `Position::from_fen`, `make_move` |
| [`movegen`](https://tymdrogin.github.io/drochess/drochess/movegen/) | Every legal move, the check test, perft | `legal_moves`, `is_square_attacked` |
| [`eval`](https://tymdrogin.github.io/drochess/drochess/eval/) | How good a position looks without looking ahead | `evaluate` |
| [`search`](https://tymdrogin.github.io/drochess/drochess/search/) | Looking ahead to choose a move | `search` |
| [`uci`](https://tymdrogin.github.io/drochess/drochess/uci/) | The text protocol with GUIs, plus `bench` and the console commands | `run`, `Uci::handle_line` |
| [`config`](https://tymdrogin.github.io/drochess/drochess/config/) | The settings a GUI can change with `setoption` | `EngineConfig` |

`src/main.rs` is tiny: `drochess bench` runs the speed test, `drochess perft
N` counts moves from the start position, no argument starts the UCI loop, and
anything else prints a usage message and exits with an error.

### The path of one command

What happens when a GUI sends `position startpos moves e2e4` and then
`go depth 4`:

```text
stdin ──► uci::run           reads one line at a time
            │
            ▼
          command::parse     text → Command::Position { start, moves }
            │
            ▼
          Uci::execute       Position::from_fen(DEFAULT_FEN), then for each
            │                move: find it among legal_moves, make_move,
            │                and push the old position's hash on `history`
            ▼
          Command::Go        search(position, history, depth 4, config, rng)
            │
            ▼
          search             depth 1, then 2, 3 and 4 (iterative deepening):
            │                legal_moves → make_move → … → evaluate
            ▼
stdout ◄── "info depth 1 score cp 0 nodes 20 time 0 nps 5095541 pv a7a6"
           "info depth 2 score cp 0 nodes 599 time 0 nps 13245179 pv b7b6 a2a3"
           "info depth 3 score cp 0 nodes 2693 time 0 nps 19792156 pv a7a6 a2a3 a6a5"
           "info depth 4 score cp -100 nodes 57424 time 1 nps 30533084 pv g7g5 d2d3 g5g4 d1g4"
           "bestmove g7g5"
```

Parsing is a pure function, separate from executing, so tests can check both
on plain strings without a real terminal.

## 2. Squares and bitboards

### Numbering the squares

Each square has a number from 0 to 63, counted along the ranks from a1
(this is called LERF, "little-endian rank-file"):

```text
  8 | 56 57 58 59 60 61 62 63
  7 | 48 49 50 51 52 53 54 55
  6 | 40 41 42 43 44 45 46 47
  5 | 32 33 34 35 36 37 38 39
  4 | 24 25 26 27 28 29 30 31
  3 | 16 17 18 19 20 21 22 23
  2 |  8  9 10 11 12 13 14 15
  1 |  0  1  2  3  4  5  6  7
    +------------------------
       a  b  c  d  e  f  g  h
```

So `index = rank × 8 + file`, the file is `index & 7` and the rank is
`index >> 3`. Moving one step in a direction always adds the same number:
north +8, east +1, north-east +9, and so on. Most engines, Stockfish
included, use this numbering.

### Bitboards

A **bitboard** is a 64-bit number where bit *i* says "something is on square
*i*". One number can hold, for example, all of White's knights, or every
square a bishop attacks. In Drochess it is the [`Bitboard`](https://tymdrogin.github.io/drochess/drochess/types/struct.Bitboard.html)
type, a wrapper around `u64` that costs nothing at run time but can't be
mixed up with an ordinary number (D8).

Questions about whole sets of squares become one or two CPU instructions:

| Question | Bitboard operation |
|---|---|
| Squares holding a piece of either colour | `white \| black` |
| Squares a knight can move to | `KNIGHT_ATTACKS[sq] & !own_pieces` |
| Is this square attacked by that set? | `attacks & square_mask != 0` |
| How many pawns? | `pawns.count()` (one `popcnt`) |
| Go through every piece | `pop_lsb` repeatedly: `x & (x - 1)` clears the lowest bit |

**Moving every piece at once.** Because a step north is +8, shifting a
bitboard left by 8 moves *every* piece in it one rank up. Drochess generates
all pawn pushes this way, with one shift for all pawns. The catch is the board
edge: shifting east by 1 moves a piece on h4 to a5. So each sideways shift is
followed by a mask such as `NOT_A_FILE` that throws away pieces that wrapped
around. The [`geometry`](https://tymdrogin.github.io/drochess/drochess/types/geometry/)
module has the masks and the explanation.

### The board

A [`Board`](https://tymdrogin.github.io/drochess/drochess/position/board/struct.Board.html)
is 12 bitboards (6 piece types × 2 colours) plus one bitboard per colour with
all of that colour's pieces. The per-colour ones repeat information, but
move generation asks "where are my pieces?" constantly, so they are kept up
to date instead of being recomputed.

A [`Position`](https://tymdrogin.github.io/drochess/drochess/position/struct.Position.html)
is the board plus everything else a FEN string holds (side to move, castling
rights, en passant square, move counters) and its Zobrist hash. It is 128
bytes and `Copy`.

### The Zobrist hash

Every feature of a position (each piece on each square, each castling-rights
combination, each en passant file, Black to move) has a fixed random 64-bit
key. A position's hash is the XOR of the keys of all its features. Because
XOR undoes itself, a move updates the hash in a few steps: XOR out the moving
piece on its old square, XOR it in on the new one, and so on. Equal positions
get equal hashes, which is how repetitions are found (section 5).

The keys are generated while compiling, with the same xorshift method as
Stockfish (D28), so they are identical in every build.

## 3. Moves in 16 bits

A [`Move`](https://tymdrogin.github.io/drochess/drochess/types/struct.Move.html)
is packed into a `u16`:

```text
 15     12 11          6 5           0
┌─────────┬─────────────┬─────────────┐
│  flags  │  to square  │ from square │
└─────────┴─────────────┴─────────────┘
  4 bits     6 bits        6 bits
```

Six bits are enough for a square (0 to 63). The four flag bits say what kind
of move it is, and their values are chosen so single bits answer common
questions:

| Flags | Kind |
|---|---|
| `0000` | quiet move |
| `0001` | double pawn push |
| `0010` / `0011` | castling, king's side / queen's side |
| `0100` | capture |
| `0101` | en passant capture |
| `1000`–`1011` | promotion to knight, bishop, rook, queen |
| `1100`–`1111` | promotion with capture |

Bit `0100` set means "capture" and bit `1000` set means "promotion", so
`is_capture()` is one AND. The moving piece isn't stored: it is whatever
stands on the from square. Two bytes per move keep move lists small. This is
the "from-to based" encoding from the chessprogramming wiki.

## 4. Finding the legal moves

Drochess finds moves in two steps (D11, D15):

```text
pseudo_legal_moves(pos)          every move the pieces' rules allow,
        │                        even ones that leave our king in check
        ▼
for each move: make_move,        keep it only if our king is not attacked
then is_square_attacked(king)    afterwards
        │
        ▼
legal_moves(pos)
```

### Step 1: pseudo-legal moves

There is one function per piece type, all built from attack sets:

- **Knights and kings** always attack the same squares from a given square,
  whatever else is on the board. Those 64 bitboards per piece are computed at
  compile time into tables (`KNIGHT_ATTACKS`, `KING_ATTACKS`), so a lookup is
  all it takes. The targets are `attacks & !own_pieces`.
- **Bishops, rooks and queens** (sliders) depend on what blocks them. Drochess
  looks them up with **magic bitboards** (M9.1): only the pieces on the
  slider's rays matter (the blocker mask, without the board edge), and
  multiplying those blockers by a per-square "magic" number and keeping the
  top 12 bits (9 for a bishop) gives an index into a precomputed table of
  attacks. The magic numbers are Volker Annuss's published "fixed shift"
  set; the table (about 707 KB, rooks and bishops sharing it) is filled once
  at start-up. It is filled by the original ray-walking functions
  (`rook_attacks_by_rays`, `bishop_attacks_by_rays`), which walk each ray
  square by square until they hit a piece (D14). They stay as the reference:
  a test checks the lookup against them for every blocker set of every
  square. A queen is a rook and a bishop together.

  An opt-in build feature, `pext` (M9.2), swaps the magic multiply for the
  BMI2 `pext` instruction, which picks out the blocker bits under the mask and
  packs them into a number below 2^12 (2^9 for a bishop): an index with no
  magic numbers and no shared slices. Its table has one entry per blocker set
  of every square (107,648 entries, about 861 KB, also filled at start-up from
  ray-walking). Magic stays the default and is what official builds and the
  Windows `drochess.exe` use, because `pext` needs a CPU with BMI2 and is slow
  on AMD before Zen 3 (D14). The PEXT build must be compiled with BMI2
  enabled (it stops with an error otherwise) and refuses to start on a CPU
  without it; see the user guide's "Building with PEXT". Both lookups are
  tested against ray-walking for every blocker set.
- **Pawns** are done for all pawns at once with shifts: one shift for single
  pushes, another for double pushes, two for captures, then masks for the
  last rank (promotions) and for the en passant square.
- **Castling** checks the rights, that the squares between king and rook are
  empty, and that the king is not in check and does not pass through or land
  on an attacked square. Castling moves are fully legal when generated.

### Step 2: the legality filter

Each move is played on a copy of the position (copy-make, D12), and the move
is kept if our king is not attacked afterwards. `make_move_if_legal(pos, move)` does
exactly this and returns the new position, or `None` for an illegal move;
`legal_moves` is `make_move_if_legal` over every pseudo-legal move. That one check catches every
case: pinned pieces, moving into check, ignoring a check, and the rare en
passant capture that uncovers an attack along the rank.

**Checking for attacks backwards.**
[`is_square_attacked`](https://tymdrogin.github.io/drochess/drochess/movegen/fn.is_square_attacked.html)
does not generate the opponent's moves. It uses symmetry: if a knight on the
king's square could jump to f3, then a knight on f3 attacks the king. So it
puts each kind of piece on the king's square in turn and checks whether the
attack set hits a real enemy piece of that kind. Pawns are the one exception,
since they capture only forwards; the table of the *defending* colour's pawn
attacks is used instead. Stockfish's `attackers_to` works the same way.

Stockfish and other top engines generate legal moves directly, using pins, to
skip the copy and the check. That is faster but has many special cases.
Drochess's approach is a few times slower and much harder to get wrong.

### Checking it: perft

[`perft`](https://tymdrogin.github.io/drochess/drochess/movegen/fn.perft.html)
counts every position reachable in *n* moves. The counts for six well-known
test positions are published, and Drochess matches all of them at full depth
(D22). If a count is wrong, `perft_divide` splits it by first move to find
the faulty subtree. Release builds run about 30 to 40 million perft nodes per
second on one thread.

## 5. Search and evaluation

### Evaluation

[`evaluate`](https://tymdrogin.github.io/drochess/drochess/eval/fn.evaluate.html)
counts material (D19): pawn 100, knight 320, bishop 330, rook 500, queen 900,
in **centipawns** (hundredths of a pawn). The score is always from the side
to move's point of view: positive means the side to move is ahead. Piece-square
tables, which also reward good squares, are planned next (see the roadmap).

### Search

[`search`](https://tymdrogin.github.io/drochess/drochess/search/fn.search.html)
looks ahead a fixed number of half-moves (6 by default, D34) and picks the
move with the best score:

```text
root (us to move)            score = best of −(child scores)
 ├─ e2e4  → them to move     score = best of −(child scores)
 │    ├─ e7e5 → us …
 │    └─ …                   at depth 0: evaluate()
 └─ d2d4 …
```

- **Negamax.** Since scores are from the side to move's view, a position
  worth +300 to one side is worth −300 to the other. One function serves both
  colours: a position's score is the best of its children's scores, negated.
- **Alpha-beta.** Two bounds go down the tree. `alpha` is the score we are
  already sure of; `beta` is the score above which the opponent would avoid
  this position, because they have a better option elsewhere. Once a move
  reaches `beta`, the remaining moves are skipped (a "cutoff"). The result is
  exactly what plain negamax finds, with far fewer positions visited. The
  `AlphaBeta` option turns it off, for comparison.
- **Equal moves.** When several moves share the best score, one is chosen at
  random. The root searches each move with its window one below the best
  score so far, so that ties aren't cut off and all of them are found. The
  `Seed` option makes the random choice repeatable (D28).
- **Lazy legality check.** The search doesn't call `legal_moves` at
  interior nodes. It walks `pseudo_legal_moves`, makes each move once with
  `make_move_if_legal`, skips it if it left our king attacked, and otherwise searches
  that same child position. Each searched move is made once instead of twice,
  and the moves after a cutoff are never checked. The nodes visited and their
  order are the same as before. The root, perft and UCI move parsing still
  use the full `legal_moves` list.
- **Iterative deepening.** `search` doesn't go straight to depth 4. It
  searches 1 half-move deep, then 2, then 3, then 4, each round from
  scratch, and the answer is the last round's. This sounds wasteful, but
  each extra half-move multiplies the work many times over, so all the
  shallower rounds together cost little next to the last one. On the bench
  positions, depths 1 to 4 together visit 3.7 million positions, against
  43.7 million for depth 5 alone: about 9 % extra (engines with more
  pruning often quote 15–20 %). What they
  buy is a good guess of the best move. Alpha-beta skips the most when the
  best move is searched first, because that move sets the bar the other
  moves must beat, and the sooner the bar is high, the sooner they are cut
  off. So each round searches the previous round's best move first (the
  rest follow in generation order). In this first step the ordering is used
  only at the root, and the gain about pays for the extra rounds: `bench`
  visits slightly fewer positions than before (42,621,456 instead of
  43,653,997). The bigger reasons come with the transposition table (below),
  which remembers each round's best move in every position, not only at
  the root, so the next round searches all of them first; and, later, with
  a clock: the engine can stop whenever its time runs out and play the last
  finished round's move, since it has an answer ready after every depth.
- **Same moves as before.** The order the root tries its moves in can't
  change the result: every move is searched with the window "one below the
  best so far" (see *Equal moves*), so each move that ties the best gets its
  exact score, and the tied moves are listed in move-generation order before
  the random pick. The score and the move played (with the same `Seed`) are
  therefore exactly those of a single search to the same depth, which a test
  checks.
- **Move order: captures first (MVV-LVA).** Besides the best move found
  earlier, the search tries captures before quiet moves, and among them the
  most valuable victim first, taking it with the least valuable piece
  first: a pawn taking a queen comes before a queen taking a pawn. This is
  "most valuable victim, least valuable attacker" (MVV-LVA). Captures are
  good moves to look at early: they often win material, so they set a high
  bar quickly, and alpha-beta then cuts off more of the other moves. En
  passant counts as a pawn taking a pawn, a capture that promotes counts as
  a capture, and the king as the most valuable attacker, so it captures
  last among equal victims. The order of the rest of the moves is
  unchanged. Only the order changes, so without the table the scores and
  moves are exactly the same, with far fewer positions searched (`bench`
  at depth 6 visits 16.5 million positions instead of 96 million).
- **The principal variation.** After each round, `go` prints an `info` line
  with the depth, the score, the positions visited and the time so far, and
  the *principal variation* (`pv`): the line the engine expects both sides
  to play. It is collected during the search in a "triangular" table: each
  level of the tree keeps its best line so far, and when a move becomes the
  best at some level, its line is that move followed by the best line found
  one level below. The last `info` line starts with the move played.
- **Mate.** A side with no legal moves is checkmated (score
  `−(32000 − distance)`, so a faster mate scores higher) or stalemated (0).
- **Draws (D20).** A position that repeats an earlier one, in the game
  (`history`) or in the search line, scores 0, as does one past the 50-move
  rule. Counting the first repeat as a draw is what Stockfish does inside its
  search: if repeating is good once, it stays good.

### The transposition table

The same position turns up again and again in a search. 1. e4 e5 2. Nf3
and 1. Nf3 e5 2. e4 reach the same board by different move orders (a
*transposition*); each round of iterative deepening searches the positions
of the round before; and the next move of the game searches much of what
this move's search saw two half-moves deeper. The
[transposition table](https://tymdrogin.github.io/drochess/drochess/search/tt/index.html)
(D31, `src/search/tt.rs`) remembers what the search learned about each
position, so it doesn't have to work it out again.

**The slots.** The table is one big array of slots, 16 bytes each, so the
default 16 MB holds about a million. A position's Zobrist key (section 2)
picks its slot, so a lookup is a single array access however full the
table is. Each slot holds:

| Field | Why |
|---|---|
| `key` | The whole 64-bit key. Millions of positions share each slot, so the probe compares the key to check that the slot holds *this* position, not another. |
| `best_move` | The best move found, searched first when the position comes up again. |
| `score` | The score found, for the side to move. |
| `depth` | How many half-moves deep the position was searched. A result is only trusted for a search at most this deep: a 2-half-move look says little to a search that wants 5. |
| `bound` | Whether `score` is exact or only a bound (below). |

When two positions want the same slot, the newer one takes it ("always
replace", D31): it is the one most likely to be needed again soon. A slot
with depth 0 is empty, since leaves (depth 0) are never stored. The slot is
chosen by multiplying the key by the number of slots and keeping the top 64
bits of the 128-bit product, which spreads the keys evenly over any number
of slots, so `Hash` can be any number of megabytes, not only a power of two.

**How the search uses it.** In `negamax`, after the repetition and 50-move
checks and before searching any move, the position is looked up. If the
slot holds it and its depth is at least the depth still to search, the
stored score may answer at once, depending on its kind:

- **Exact:** the score is the position's value, so it is returned.
- **Lower bound ("at least"):** the position was cut off last time (a move
  reached `beta`), so it is worth at least the score. If that already
  reaches this node's `beta`, it is a cutoff again, without searching.
- **Upper bound ("at most"):** no move beat `alpha` last time, so it is
  worth at most the score. If that is no more than this node's `alpha`,
  the side to move has something at least as good elsewhere.

For example, searching with `alpha` = 0 and `beta` = 50: a stored "at least
80" answers 80, and a stored "at most −20" answers −20, while "at least 10"
or "at most 30" don't decide anything, so the position is searched. Either
way, the stored best move (if any) is searched first. After the moves, the
result is stored: "at least" if it reached `beta`, "at most" if it never
beat the `alpha` the node started with, otherwise exact, with the move
that scored it ("at most" stores no move: every move was only "no better
than `alpha`", so none is known to be best). With `AlphaBeta` off nothing is
ever cut off, so every stored score is exact.

The stored best move is only searched if it is in the position's own list of
moves. Two different positions with the same 64-bit key are possible, though
very unlikely; this check makes sure a move from the wrong position is never
played. The root itself is never answered from the table, since it must
find every equally best move; it only uses the table's move as its first
move in the first round.

**Mate scores** count half-moves from the root (`32000 − distance`), but the
same position can sit at different distances from the root. So a mate is
stored counted from the position itself and converted back when it is read:
a mate found 3 half-moves from the root at a position 2 half-moves down is
stored as "mate in 1 from here", and read at a position 4 half-moves down
as "mate 5 half-moves from the root".

**Where the savings come from.** `bench` visits 12.5 million positions
instead of 42.6 million and takes 0.6 s instead of 1.5 s. Most of the
gain comes from searching the best move first in *every* position, not
only at the root: alpha-beta cuts off most when the first move is the
best, and each round of iterative deepening leaves the best move of the
round before in the table. Exact hits on transpositions and bound cutoffs
add to it. Each position now costs more (a lookup and a store, and the
memory they touch), so nodes per second drop by about a third; the time
for the same depth is what counts (D31).

**What it gives up.** A position's key doesn't include how it was reached,
so a score that came from a repetition draw in one line can be reused in
another line where the position doesn't repeat (the *repetition caveat*,
shared by every engine with a table), and the 50-move counter isn't part of
the key either. A stored result can also be deeper than the search asked
for. Results can therefore differ a little from a search without the table.
On the 49 bench positions at depths 4, 5 and 6 the scores are all the same,
and so are the moves with seed 1; with seed 3, one position at depth 5
plays a different one of its equally good moves, because the table changed
which moves tied for best.
A table cutoff also leaves that position's part of the principal variation
empty, so the `pv` in an `info` line can be shorter than the depth.

**Lifetime.** The UCI engine owns the table, so it lasts from one `go` to
the next for the whole game. `ucinewgame` and the `Clear Hash` button wipe
it, `setoption name Hash value N` replaces it with an empty one of N MB, and
with `KeepHash` off it is wiped before every move. `bench` has a table of
its own, of `Hash` MB, and wipes it before each of its 49 positions, so its
node count is the same every run. `Hash` 0 means no table at all: the search
is then exactly the one without it.

### What it doesn't do yet

The search stops at a fixed depth and scores the leaf as it stands, even in
the middle of an exchange. In the example in section 1, after `e2e4` it reports −100 at
depth 4: White moves last in a 4-half-move line, so every Black move seems
to lose something to a capture on the fourth half-move whose answer lies
beyond the horizon (its planned line `g7g5 d2d3 g5g4 d1g4` ends with the
queen taking a pawn). This is the *horizon effect*. Quiescence search (keep
searching captures at the leaves), move ordering (MVV-LVA), piece-square
tables and time management are planned next (see the roadmap).

### Measuring

`drochess bench` searches 49 standard positions (Stockfish's list) and prints
the node count and speed. The node count is the same on every machine, so it
shows whether a change altered the search. `scripts/match.py` plays two
versions against each other with fastchess to measure Elo, and
`scripts/measure.py` fills in [PROGRESS.md](PROGRESS.md).
