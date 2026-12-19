//! Search: looking ahead to find the best move (D18).
//!
//! Negamax to a fixed depth with alpha-beta pruning: every legal move is
//! tried (the lazy legality check: legality is checked as each move is made, so a move that a cutoff
//! skips costs nothing), every reply to it, and so on; at the leaves the search
//! goes on through the captures (quiescence search, below) and then scores the
//! position with [`evaluate`], and branches that can't change the result are skipped.
//!
//! "Negamax" is minimax written once instead of twice. Scores are always
//! from the side to move's view, so a position that is +300 for the side to
//! move is −300 for the opponent who moved into it. Each side then just
//! takes the move with the highest negated score of its reply, and the same
//! function serves both colours.
//!
//! "Alpha-beta" carries two bounds down the tree. `alpha` is the score the
//! side to move is already sure of from a move searched earlier; `beta` is
//! the score above which the opponent, one level up, would never allow this
//! position, because they already have a better alternative. As soon as one
//! move reaches `beta` (a "cutoff"), the remaining moves are skipped: the
//! opponent won't come here, so how much better it gets doesn't matter. The
//! score at the root is exactly what plain negamax finds, with far fewer
//! nodes. Turning the `AlphaBeta` option off never cuts off: plain negamax.
//!
//! Iterative deepening: [`search`] searches depth 1, then 2, and so on up
//! to the depth asked for, and each round tries the previous round's best
//! move first at the root, where alpha-beta gains most from a good first
//! move. The answer is the last round's, exactly what one search straight
//! to that depth finds; each round also gives a principal variation (the
//! line both sides are expected to play) for UCI's `info` lines.
//!
//! The transposition table ([`tt`], D31) remembers what the search found in
//! each position: its score, how deep it was searched, whether that score is
//! exact or only a bound, and its best move. When a position comes up again
//! (by another move order, in the next round, or on the next move of the
//! game) and was remembered from a search at least as deep, the search can
//! often return the remembered score instead of searching; otherwise it
//! searches the remembered move first.
//!
//! Quiescence search (D35): at the end of each line, instead of scoring the
//! position at once, the search goes on through the captures until the
//! position is quiet, so it doesn't "win" material that would be taken back
//! just beyond its depth. The `Quiescence` option turns it off.
//!
//! Stopping early (D37): [`search_limited`] can also stop at a node limit,
//! at a deadline, or when another part of the engine sets a shared flag.
//! Every 2,048 nodes the search checks them; once one is reached, every
//! node returns at once without storing anything, the depth being searched
//! is thrown away, and the last fully searched depth answers.
//!
//! Draws (D20): a position that repeats one earlier in the game or in the
//! search line, or that reaches the 50-move rule, scores 0. Counting the
//! first repeat as a draw, as Stockfish does inside its search, is enough:
//! if repeating is good for one side once, it will be again.

mod ordering;
pub mod tt;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::config::EngineConfig;
use crate::eval::{Score, evaluate};
use crate::movegen::{
    MoveList, is_in_check, legal_moves, make_move_if_legal_into, pseudo_legal_captures,
    pseudo_legal_moves,
};
use crate::position::Position;
use crate::types::Move;
use ordering::{order_moves, sort_by_mvv_lva};
use tt::{Bound, Entry, TranspositionTable, score_from_table, score_to_table};

/// The score of giving checkmate on the move. Being mated `ply` half-moves
/// from the root scores `-(MATE - ply)`, so a faster mate scores higher and
/// the engine prefers it (and delays being mated as long as it can).
pub const MATE: Score = 32_000;

/// Above every real score, mates included: the bounds of a full window.
const INFINITY: Score = MATE + 1;

/// Scores within this many plies of [`MATE`] are mate scores. No search
/// gets anywhere near this deep.
pub(crate) const MAX_MATE_PLY: Score = 256;

/// How often the search checks its limits, in nodes (D37): often enough to
/// stop within a fraction of a millisecond, rarely enough to cost nothing.
const CHECK_INTERVAL: u64 = 2048;

/// The deepest search a `go` with a node or time limit but no depth runs:
/// in practice, until the limit is reached.
pub const MAX_DEPTH: u8 = 64;

/// What a search found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchResult {
    /// The move to play, or `None` when there is no legal move.
    pub best_move: Option<Move>,
    /// The position's score for the side to move, from the search.
    pub score: Score,
    /// Positions visited: every position reached by a move, leaves included.
    pub nodes: u64,
    /// The last depth searched to the end, which the move and score come
    /// from. 0 when there is no legal move, or when the search stopped
    /// before depth 1 was finished.
    pub depth: u8,
}

/// When a search stops (D37). Without a node limit or a deadline, it stops
/// after `max_depth`; with several limits, the first one reached wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The deepest depth to search, in half-moves (at least 1).
    pub max_depth: u8,
    /// Stop after this many nodes: exactly this many are counted.
    pub max_nodes: Option<u64>,
    /// Stop once this moment has passed (the hard limit).
    pub deadline: Option<Instant>,
    /// Don't start another depth once this moment has passed (the soft
    /// limit): the depth just finished answers.
    pub soft_deadline: Option<Instant>,
}

impl Limits {
    /// A search to `max_depth`, with no other limit.
    pub fn depth(max_depth: u8) -> Self {
        Self {
            max_depth,
            max_nodes: None,
            deadline: None,
            soft_deadline: None,
        }
    }
}

/// The flag of a search that nothing can interrupt: never set.
static NEVER_INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Searches `pos` to `depth` half-moves (at least 1) and returns the best
/// move. `history` holds the Zobrist keys of the game's earlier positions,
/// oldest first, for repetitions. `table` is the transposition table to
/// read and fill, or `None` to search without one (`Hash` 0). When several
/// moves share the best score, `rng` picks one of them (with the
/// `RandomTies` option on), so games vary while the `Seed` option can still
/// replay them.
pub fn search(
    pos: &Position,
    history: &[u64],
    depth: u8,
    config: &EngineConfig,
    table: Option<&mut TranspositionTable>,
    rng: &mut fastrand::Rng,
) -> SearchResult {
    search_with_info(pos, history, depth, config, table, rng, |_| {})
}

/// What one finished round of iterative deepening found, for UCI's `info`
/// lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepthInfo<'a> {
    /// The depth of the round, in half-moves.
    pub depth: u8,
    /// The root position's score at this depth, for the side to move.
    pub score: Score,
    /// Positions visited since the search began, earlier rounds included.
    pub nodes: u64,
    /// The principal variation: the line both sides are expected to play,
    /// starting with the root move. In the last round it starts with the
    /// move the search returns.
    pub pv: &'a [Move],
}

/// [`search`], calling `on_depth_completed` after each depth is fully
/// searched (iterative deepening searches depth 1, then 2, and so on up to
/// `depth`). It is not called when the side to move has no legal move.
///
/// Without a table, the result is the same as one search straight to
/// `depth`: the root keeps searching every move with a window one below the
/// best score so far, so its score and its set of equally best moves don't
/// depend on the order in which the moves are tried. With a table it can
/// differ a little, since a remembered result may come from a deeper search
/// than the one asked for.
///
/// The move played is one of the equally best moves, listed in
/// move-generation order: with the `RandomTies` option on, `rng` is drawn
/// once to pick one; with it off, the first is played and `rng` isn't used.
pub fn search_with_info(
    pos: &Position,
    history: &[u64],
    depth: u8,
    config: &EngineConfig,
    table: Option<&mut TranspositionTable>,
    rng: &mut fastrand::Rng,
    on_depth_completed: impl FnMut(&DepthInfo),
) -> SearchResult {
    search_limited(
        pos,
        history,
        Limits::depth(depth),
        config,
        table,
        rng,
        &NEVER_INTERRUPTED,
        on_depth_completed,
    )
}

/// [`search_with_info`] that can stop early (D37): at `limits`, or as soon
/// as it sees `interrupt` set, which it checks every 2,048 nodes with its
/// node and time limits. The depth being searched when it stops is thrown
/// away: the move, score and tied moves are those of the last depth
/// searched to the end, exactly as a search to that depth finds them.
///
/// `on_depth_completed` is called after each depth is searched to the end,
/// as in [`search_with_info`]. If the search stopped and the move picked
/// among the tied ones isn't the one that depth's call showed, it is called
/// once more for that depth, with the picked move's line.
///
/// If the search stops before depth 1 is finished, it still returns a legal
/// move: the table's best move for this position if it has one, otherwise
/// the first move in search order, with score 0 and depth 0, without
/// calling `on_depth_completed` or drawing from `rng`.
#[allow(clippy::too_many_arguments)]
pub fn search_limited(
    pos: &Position,
    history: &[u64],
    limits: Limits,
    config: &EngineConfig,
    table: Option<&mut TranspositionTable>,
    rng: &mut fastrand::Rng,
    interrupt: &AtomicBool,
    mut on_depth_completed: impl FnMut(&DepthInfo),
) -> SearchResult {
    let max_depth = limits.max_depth.max(1);
    let mut searcher = Searcher::new(config, history);
    searcher.table = table;
    searcher.set_limits(&limits, interrupt);
    let Some(Completed { depth, root }) =
        searcher.iterative_deepening(pos, max_depth, &mut on_depth_completed)
    else {
        // Stopped inside depth 1: any legal move beats none. Ordered as
        // the root orders them, so the table's move comes first.
        let mut moves = MoveList::from_moves(&legal_moves(pos));
        order_moves(
            pos,
            &mut moves,
            searcher.probe(pos.zobrist_key).and_then(|e| e.best_move),
        );
        return SearchResult {
            best_move: moves.first(),
            score: 0,
            nodes: searcher.nodes,
            depth: 0,
        };
    };
    if root.lines.is_empty() {
        return SearchResult {
            best_move: None,
            score: root.score,
            nodes: searcher.nodes,
            depth: 0,
        };
    }
    let chosen = if config.random_ties {
        rng.usize(..root.lines.len())
    } else {
        0
    };
    let pv = &root.lines[chosen];
    // The deepest depth wasn't shown yet (see `iterative_deepening`); a
    // shallower one was, with its first line, which may not be the pick.
    if depth == max_depth || chosen != 0 {
        on_depth_completed(&DepthInfo {
            depth,
            score: root.score,
            nodes: searcher.nodes,
            pv,
        });
    }
    SearchResult {
        best_move: Some(pv[0]),
        score: root.score,
        nodes: searcher.nodes,
        depth,
    }
}

/// What a search of the root to one depth found: the best score and, for
/// every move that reaches it, its principal variation (the move first),
/// in move-generation order. With no legal move, the mate or stalemate
/// score and no lines.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RootSearchResult {
    score: Score,
    lines: Vec<Vec<Move>>,
}

/// How a search of the root to one depth ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RootOutcome {
    /// Every move was searched.
    Done(RootSearchResult),
    /// A limit was reached first; what was found is thrown away.
    Interrupted,
}

/// The last depth that iterative deepening searched to the end, and what
/// the root's search to that depth found.
struct Completed {
    depth: u8,
    root: RootSearchResult,
}

/// The state of one search: the settings it reads, the nodes counted, the
/// transposition table it uses, and the keys of every position before the
/// current one: the game's, then the search line's, which grows and shrinks
/// as the search goes down and up.
struct Searcher<'t> {
    alpha_beta: bool,
    quiescence: bool,
    piece_square_tables: bool,
    null_move: bool,
    /// How many null-move searches were started, for the tests.
    #[cfg(test)]
    null_searches: u64,
    /// The transposition table, borrowed from its owner (the UCI engine, or
    /// `bench`) for this one search; `None` searches without one.
    table: Option<&'t mut TranspositionTable>,
    nodes: u64,
    history: Vec<u64>,
    /// The principal variation of the node at each ply, rebuilt as the
    /// search goes: `pv[ply]` is the best line found so far from the
    /// position `ply` half-moves below the root (a "triangular" PV table).
    pv: Vec<Vec<Move>>,
    /// Set by another part of the engine to stop the search (D37).
    interrupt: &'t AtomicBool,
    max_nodes: Option<u64>,
    deadline: Option<Instant>,
    soft_deadline: Option<Instant>,
    /// The node count at which the limits are checked next: the next
    /// multiple of [`CHECK_INTERVAL`], or the node limit if it comes first,
    /// so that the search stops at exactly the node limit.
    next_check: u64,
    /// Set once a limit is reached, and never cleared: from then on every
    /// node returns at once, and every caller, on seeing it after a child
    /// returns, returns too without using the child's score.
    stopped: bool,
}

impl<'t> Searcher<'t> {
    /// A searcher without a transposition table.
    fn new(config: &EngineConfig, history: &[u64]) -> Self {
        Self {
            alpha_beta: config.alpha_beta,
            quiescence: config.quiescence,
            piece_square_tables: config.piece_square_tables,
            null_move: config.null_move,
            #[cfg(test)]
            null_searches: 0,
            table: None,
            nodes: 0,
            history: history.to_vec(),
            pv: Vec::new(),
            interrupt: &NEVER_INTERRUPTED,
            max_nodes: None,
            deadline: None,
            soft_deadline: None,
            next_check: CHECK_INTERVAL,
            stopped: false,
        }
    }

    /// Makes the search stop at `limits`' node limit and deadline, or when
    /// `interrupt` is set. The depth limit is passed to
    /// [`Searcher::iterative_deepening`] instead.
    fn set_limits(&mut self, limits: &Limits, interrupt: &'t AtomicBool) {
        self.interrupt = interrupt;
        self.max_nodes = limits.max_nodes;
        self.deadline = limits.deadline;
        self.soft_deadline = limits.soft_deadline;
        self.next_check = CHECK_INTERVAL.min(limits.max_nodes.unwrap_or(u64::MAX));
    }

    /// Called right after a node is counted: whether the search must stop
    /// now. Only one comparison, except every [`CHECK_INTERVAL`] nodes.
    #[inline(always)]
    fn out_of_budget(&mut self) -> bool {
        self.nodes >= self.next_check && self.check_limits()
    }

    /// Checks the node limit, the deadline and the interrupt flag, sets
    /// `stopped` if one is reached, and plans the next check.
    #[cold]
    #[inline(never)]
    fn check_limits(&mut self) -> bool {
        // The clock is read only when there is a deadline. `Relaxed` is
        // enough: the flag carries no other data, and seeing it a check
        // late only costs 2,048 nodes.
        self.stopped = self.max_nodes.is_some_and(|max| self.nodes >= max)
            || self
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
            || self.interrupt.load(Ordering::Relaxed);
        let next = (self.nodes / CHECK_INTERVAL + 1) * CHECK_INTERVAL;
        self.next_check = next.min(self.max_nodes.unwrap_or(u64::MAX));
        self.stopped
    }

    /// Searches `child`, the position after the side to move in `pos`
    /// played a move, from the view of the side that moved: the child's
    /// score, negated. `pos` goes on the history for the child's repetition
    /// check.
    fn search_child(
        &mut self,
        pos: &Position,
        child: &Position,
        depth: u8,
        ply: Score,
        alpha: Score,
        beta: Score,
    ) -> Score {
        self.history.push(pos.zobrist_key);
        let score = -self.negamax(child, depth - 1, ply + 1, -beta, -alpha, true);
        self.history.pop();
        score
    }

    /// Iterative deepening: searches the root to depth 1, 2, … up to
    /// `max_depth`, or until a limit stops it (inside a depth, or after one
    /// once the soft deadline has passed), and returns the last depth
    /// searched to the end, or `None` if the search stopped inside depth 1.
    /// Each round tries the previous round's best move first (the first of
    /// the tied ones in move-generation order), then the rest in generation
    /// order. Calls `on_depth_completed` after each depth but `max_depth`
    /// is fully searched, with the first line.
    fn iterative_deepening(
        &mut self,
        pos: &Position,
        max_depth: u8,
        on_depth_completed: &mut impl FnMut(&DepthInfo),
    ) -> Option<Completed> {
        let mut completed = None;
        let mut previous_best = None;
        for depth in 1..=max_depth {
            let RootOutcome::Done(root) = self.search_root(pos, depth, previous_best) else {
                break; // Thrown away: the last completed depth answers.
            };
            let Some(line) = root.lines.first() else {
                // No legal move: every depth says the same.
                return Some(Completed { depth, root });
            };
            if depth < max_depth {
                on_depth_completed(&DepthInfo {
                    depth,
                    score: root.score,
                    nodes: self.nodes,
                    pv: line,
                });
            }
            previous_best = Some(line[0]);
            completed = Some(Completed { depth, root });
            // The soft limit: the clock is read only when there is one.
            if self
                .soft_deadline
                .is_some_and(|soft| Instant::now() >= soft)
            {
                break;
            }
        }
        completed
    }

    /// [`Searcher::iterative_deepening`] to `depth` without limits: the
    /// root's result at that depth.
    #[cfg(test)]
    fn deepen(
        &mut self,
        pos: &Position,
        depth: u8,
        on_depth_completed: &mut impl FnMut(&DepthInfo),
    ) -> RootSearchResult {
        self.iterative_deepening(pos, depth, on_depth_completed)
            .expect("no limit was set")
            .root
    }

    /// [`Searcher::search_root`] in generation order, keeping only the moves: the
    /// best score and every move that reaches it.
    #[cfg(test)]
    fn best_moves(&mut self, pos: &Position, depth: u8) -> (Score, Vec<Move>) {
        let RootOutcome::Done(root) = self.search_root(pos, depth, None) else {
            panic!("no limit was set");
        };
        (root.score, root.lines.iter().map(|line| line[0]).collect())
    }

    /// The root of the search, to `depth`: see [`RootSearchResult`], or
    /// [`RootOutcome::Interrupted`] if a limit stopped it. `previous_best`,
    /// when it is a legal move, is searched before the others; in the first
    /// round, when there is none yet, the table's best move for this
    /// position (from an earlier move of the game) takes its place. The root
    /// itself is never cut off by the table, since it must find every
    /// equally best move, and isn't stored.
    ///
    /// To find *all* the equally best moves, each move is searched with a window
    /// starting one below the best score so far, instead of at it. A move that
    /// only ties would otherwise cut off and come back as "no better", which
    /// can't be told apart from "worse". This costs a few nodes and keeps the
    /// random choice among ties exactly as it was without pruning. It also
    /// makes the result independent of the order the moves are tried in:
    /// every move that reaches the best score gets its exact score, and every
    /// other move a score below it.
    fn search_root(
        &mut self,
        pos: &Position,
        depth: u8,
        previous_best: Option<Move>,
    ) -> RootOutcome {
        let needed = usize::from(depth) + 1;
        if self.pv.len() < needed {
            self.pv.resize_with(needed, || Vec::with_capacity(needed));
        }
        let generated = legal_moves(pos);
        let first = previous_best.or_else(|| self.probe(pos.zobrist_key)?.best_move);
        let mut moves = MoveList::from_moves(&generated);
        order_moves(pos, &mut moves, first);
        let mut best_score = -INFINITY;
        // (Generation index, principal variation) of each best move.
        let mut best: Vec<(usize, Vec<Move>)> = Vec::new();
        for m in moves.iter() {
            let alpha = if self.alpha_beta {
                best_score - 1
            } else {
                -INFINITY
            };
            let child = pos.make_move(m);
            let score = self.search_child(pos, &child, depth, 0, alpha, INFINITY);
            if self.stopped {
                return RootOutcome::Interrupted;
            }
            if score > best_score {
                best_score = score;
                best.clear();
            }
            if score == best_score {
                let mut line = Vec::with_capacity(self.pv[1].len() + 1);
                line.push(m);
                line.extend_from_slice(&self.pv[1]);
                // The tied moves are reported in generation order.
                let i = generated
                    .iter()
                    .position(|&g| g == m)
                    .expect("m was generated");
                best.push((i, line));
            }
        }
        if best.is_empty() {
            return RootOutcome::Done(RootSearchResult {
                score: no_moves_score(pos, 0),
                lines: Vec::new(),
            });
        }
        best.sort_unstable_by_key(|&(i, _)| i);
        RootOutcome::Done(RootSearchResult {
            score: best_score,
            lines: best.into_iter().map(|(_, line)| line).collect(),
        })
    }

    /// Records `m` as the best move found so far at `ply`: that ply's
    /// principal variation becomes `m` followed by the one below it.
    fn update_pv(&mut self, ply: Score, m: Move) {
        let ply = ply as usize;
        let (upper, lower) = self.pv.split_at_mut(ply + 1);
        let line = &mut upper[ply];
        line.clear();
        line.push(m);
        line.extend_from_slice(&lower[0]);
    }

    /// What the transposition table holds for the position with `key`, if
    /// there is a table and it holds that position.
    fn probe(&self, key: u64) -> Option<Entry> {
        self.table.as_ref()?.probe(key)
    }

    /// The score of `pos` for the side to move, searched `depth` more
    /// half-moves. `ply` is how far `pos` is from the root, used for mate
    /// scores.
    ///
    /// The result is exact when it lies strictly between `alpha` and `beta`.
    /// At or below `alpha` it only says "no better than this", and at or above
    /// `beta` only "at least this", since the search stopped early. Those are
    /// the cases the caller discards anyway.
    ///
    /// With a transposition table, the position is looked up first. A result
    /// stored from a search at least as deep as this one can answer at once
    /// (see [`Searcher::table_cutoff`]); then the node's principal variation
    /// stays empty, so the `info` line's `pv` can be shorter than the depth.
    /// Otherwise the stored best move is searched first, and the result is
    /// stored when the moves are done.
    ///
    /// Null-move pruning (roadmap S6 step 1) comes next, when `null_allowed`
    /// (the move into this position was not itself a pass); see
    /// [`Searcher::null_move_cutoff`].
    ///
    /// Once the search is stopped (D37), it returns 0 at once, a score the
    /// caller must not use, and stores nothing.
    fn negamax(
        &mut self,
        pos: &Position,
        depth: u8,
        ply: Score,
        mut alpha: Score,
        beta: Score,
        null_allowed: bool,
    ) -> Score {
        self.nodes += 1;
        if self.out_of_budget() {
            return 0;
        }
        self.pv[ply as usize].clear();
        if pos.repetitions(&self.history) > 0 {
            return 0;
        }
        if pos.fifty_move_rule_reached() {
            // A mate on the 100th half-move still wins.
            return if legal_moves(pos).is_empty() {
                no_moves_score(pos, ply)
            } else {
                0
            };
        }
        if depth == 0 {
            // Leaves are not stored in the table (see `quiescence`).
            if !self.quiescence {
                return evaluate(pos, self.piece_square_tables);
            }
            let score = self.quiescence(pos, alpha, beta);
            // A score from a stopped quiescence search means nothing.
            return if self.stopped { 0 } else { score };
        }
        let stored = self.probe(pos.zobrist_key);
        if let Some(score) =
            stored.and_then(|entry| self.table_cutoff(entry, depth, ply, alpha, beta))
        {
            return score;
        }
        if null_allowed && self.null_move_cutoff(pos, depth, ply, beta) {
            // A score from a stopped null search means nothing.
            return if self.stopped { 0 } else { beta };
        }
        let original_alpha = alpha;
        // Lazy legality check: each move is checked as it is made, so a move
        // after a cutoff is never checked. The table's best move comes first,
        // then the captures by MVV-LVA, then the quiet moves in generation
        // order. Finding the stored move in this position's own move list is
        // what makes it safe to play: a move remembered for another position
        // that shares the key, which can happen though it's very unlikely,
        // isn't in the list, and is then simply not moved forward.
        let mut moves = pseudo_legal_moves(pos);
        order_moves(pos, &mut moves, stored.and_then(|entry| entry.best_move));
        let mut best = -INFINITY;
        let mut best_move = None;
        // One slot for every child of this node; each move is written into it.
        let mut child = *pos;
        for m in moves.iter() {
            if !make_move_if_legal_into(pos, m, &mut child) {
                continue;
            }
            // The child's window is ours flipped: its alpha is our -beta.
            let score = self.search_child(pos, &child, depth, ply, alpha, beta);
            if self.stopped {
                return 0; // Nothing is stored, so the table stays right.
            }
            if score > best {
                best = score;
                best_move = Some(m);
            }
            if score > alpha {
                alpha = score;
                self.update_pv(ply, m);
            }
            if self.alpha_beta && alpha >= beta {
                break; // Cutoff: the opponent won't allow this position.
            }
        }
        if best_move.is_none() {
            // No legal move. Not stored: finding that out is cheap.
            return no_moves_score(pos, ply);
        }
        let bound = self.bound(best, original_alpha, beta);
        self.store(Entry {
            key: pos.zobrist_key,
            // After an upper bound every move was only "no better than
            // alpha", so none is known to be the best: no move is stored.
            best_move: if bound == Bound::Upper {
                None
            } else {
                best_move
            },
            score: score_to_table(best, ply),
            depth,
            bound,
        });
        best
    }

    /// Null-move pruning (roadmap S6 step 1): whether `pos` can be cut off
    /// at `beta` because even passing the turn holds it. If the side to move
    /// lets the opponent move twice in a row and a shallower search still
    /// scores at least `beta`, a real move would almost surely do too, so
    /// the opponent won't allow this position. Also true when the search
    /// was stopped inside the null search; the caller checks that first.
    ///
    /// Only tried at depth 3 or more (shallower, the null search costs about
    /// what it saves), never in check (passing would leave the king to be
    /// taken), never with only king and pawns (zugzwang: there passing can
    /// be better than every legal move, so "passing holds" proves nothing),
    /// and only when the evaluation already reaches `beta`. The evaluation
    /// never comes near [`MATE`], so `beta` is then never a mate score, and
    /// returning it can't claim a mate the null search found. The root never
    /// gets here, so every root move keeps its exact score.
    ///
    /// The null search is reduced by `R` = 2 + depth / 4 plies more than a
    /// move would be, with a zero window just under `beta`: it only has to
    /// answer "at least `beta` or not". Its result is not stored.
    fn null_move_cutoff(&mut self, pos: &Position, depth: u8, ply: Score, beta: Score) -> bool {
        if !self.null_move
            || depth < 3
            || !pos.has_non_pawn_material()
            || is_in_check(pos)
            || evaluate(pos, self.piece_square_tables) < beta
        {
            return false;
        }
        #[cfg(test)]
        {
            self.null_searches += 1;
        }
        let reduction = 2 + depth / 4;
        let passed = pos.pass_turn();
        self.history.push(pos.zobrist_key);
        let score = -self.negamax(
            &passed,
            depth.saturating_sub(1 + reduction),
            ply + 1,
            -beta,
            -beta + 1,
            false,
        );
        self.history.pop();
        self.stopped || score >= beta
    }

    /// Quiescence search (D35): the score of `pos`, a position at the end of
    /// a line, once the captures are played out. The window is as in
    /// [`Searcher::negamax`], and so is the meaning of the result. The
    /// caller has counted `pos` as a node; each position reached here by a
    /// move is counted too.
    ///
    /// The side to move may "stand pat": decline every capture and keep the
    /// evaluation, so the evaluation is its floor. If that already reaches
    /// `beta`, the opponent won't allow this position: a cutoff. Otherwise
    /// every capture and queen promotion is tried, in MVV-LVA order, each
    /// answered the same way, with no depth limit: every capture removes a
    /// piece, so the lines end. Checking moves are not searched.
    ///
    /// Known limits, for a later item: being in check is not treated
    /// specially (the side in check may still stand pat), and mate and
    /// stalemate are not recognised here, since that would mean generating
    /// every legal move at every quiescence node.
    ///
    /// It always prunes, even with `AlphaBeta` off: without cutoffs the
    /// capture sequences explode, and that option only exists to check plain
    /// negamax against perft. Nothing here reads or writes the transposition
    /// table, and repetitions are not checked (every move here is a capture
    /// or a promotion, which can't repeat a position). Once the search is
    /// stopped, it returns 0, as [`Searcher::negamax`] does.
    fn quiescence(&mut self, pos: &Position, mut alpha: Score, beta: Score) -> Score {
        let stand_pat = evaluate(pos, self.piece_square_tables);
        if stand_pat >= beta {
            return stand_pat;
        }
        alpha = alpha.max(stand_pat);
        let mut moves = pseudo_legal_captures(pos);
        sort_by_mvv_lva(pos, moves.as_mut_slice());
        let mut child = *pos;
        for m in moves.iter() {
            if !make_move_if_legal_into(pos, m, &mut child) {
                continue;
            }
            self.nodes += 1;
            if self.out_of_budget() {
                return 0;
            }
            let score = -self.quiescence(&child, -beta, -alpha);
            if self.stopped {
                return 0;
            }
            if score >= beta {
                return score;
            }
            alpha = alpha.max(score);
        }
        alpha
    }

    /// The score to return at once for a position the table already knows,
    /// or `None` when the position must be searched. `entry` is the stored
    /// result; `depth`, `ply`, `alpha` and `beta` are this node's.
    ///
    /// The stored result is used only if it came from a search at least
    /// `depth` deep, and then by its kind:
    ///
    /// - [`Bound::Exact`]: the score is the position's value, so it is the
    ///   answer.
    /// - [`Bound::Lower`]: the position is worth at least the score. If that
    ///   already reaches `beta`, the opponent won't allow it whatever the
    ///   exact value is: a cutoff, as if a move had just reached `beta`.
    /// - [`Bound::Upper`]: the position is worth at most the score. If that
    ///   is no better than `alpha`, the side to move already has something
    ///   at least as good elsewhere.
    ///
    /// For example, with `alpha` = 0 and `beta` = 50, a stored "at least 80"
    /// answers 80 and a stored "at most −20" answers −20, while "at least 10"
    /// or "at most 30" say too little, and the position is searched.
    ///
    /// With `AlphaBeta` off, only exact scores are used: plain negamax never
    /// cuts off, so it never stores a bound.
    fn table_cutoff(
        &self,
        entry: Entry,
        depth: u8,
        ply: Score,
        alpha: Score,
        beta: Score,
    ) -> Option<Score> {
        if entry.depth < depth {
            return None; // Searched less deep than we need: only a hint.
        }
        let score = score_from_table(entry.score, ply);
        let usable = match entry.bound {
            Bound::Exact => true,
            Bound::Lower => self.alpha_beta && score >= beta,
            Bound::Upper => self.alpha_beta && score <= alpha,
        };
        usable.then_some(score)
    }

    /// The kind of score `best` is, from where it lies against the window
    /// it was searched with (`alpha` as it was before the moves, and `beta`):
    ///
    /// - at or above `beta`: the moves were cut off, so the score is a
    ///   lower bound ([`Bound::Lower`], "at least");
    /// - at or below `alpha`: no move beat `alpha`, and each was only shown
    ///   to be no better than it, so the score is an upper bound
    ///   ([`Bound::Upper`], "at most");
    /// - in between: exact.
    ///
    /// With `AlphaBeta` off, nothing is ever cut off, so every score is exact.
    fn bound(&self, best: Score, alpha: Score, beta: Score) -> Bound {
        if !self.alpha_beta {
            Bound::Exact
        } else if best >= beta {
            Bound::Lower
        } else if best <= alpha {
            Bound::Upper
        } else {
            Bound::Exact
        }
    }

    /// Stores `entry` in the transposition table, if there is one.
    fn store(&mut self, entry: Entry) {
        // A stopped search's results are unfinished: storing one would
        // leave a wrong score for later searches (D37).
        debug_assert!(!self.stopped, "a stopped search must not store");
        if let Some(table) = self.table.as_mut() {
            table.store(entry);
        }
    }
}

/// The score when the side to move has no legal move: checkmated if in
/// check, otherwise stalemate, which is a draw.
fn no_moves_score(pos: &Position, ply: Score) -> Score {
    if is_in_check(pos) { -(MATE - ply) } else { 0 }
}

/// Mate distance in full moves, for UCI's `score mate N`: positive when the
/// side to move mates, negative when it is mated. `None` for other scores.
pub fn mate_in(score: Score) -> Option<Score> {
    if score >= MATE - MAX_MATE_PLY {
        Some((MATE - score + 1) / 2)
    } else if score <= -(MATE - MAX_MATE_PLY) {
        Some(-(MATE + score) / 2)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh 1 MB transposition table, for the tests that search with one.
    fn small_table() -> TranspositionTable {
        TranspositionTable::new(1).unwrap()
    }

    /// Searches `fen` with a transposition table, as the engine does.
    fn search_fen(fen: &str, depth: u8) -> SearchResult {
        search(
            &Position::from_fen(fen).unwrap(),
            &[],
            depth,
            &material_only(),
            Some(&mut small_table()),
            &mut fastrand::Rng::with_seed(1),
        )
    }

    /// The default settings with the piece-square tables off: the
    /// evaluation the pins before S3 were made with (material only).
    fn material_only() -> EngineConfig {
        EngineConfig {
            piece_square_tables: false,
            null_move: false,
            ..EngineConfig::default()
        }
    }

    /// The default settings without null-move pruning: the search the pins
    /// from S3 to S6.1 were made with.
    fn with_tables() -> EngineConfig {
        EngineConfig {
            null_move: false,
            ..EngineConfig::default()
        }
    }

    fn without_alpha_beta() -> EngineConfig {
        EngineConfig {
            alpha_beta: false,
            ..material_only()
        }
    }

    fn without_quiescence() -> EngineConfig {
        EngineConfig {
            quiescence: false,
            ..material_only()
        }
    }

    /// Pinned cases: position, depth, equally best moves, score, nodes.
    type Pins<'a> = [(&'a str, u8, &'a [&'a str], Score, u64)];

    /// Checks each pinned case with `config`, with a fresh 1 MB table or
    /// none.
    fn check_pins(config: &EngineConfig, with_table: bool, cases: &Pins) {
        for &(fen, depth, moves, score, nodes) in cases {
            let pos = Position::from_fen(fen).unwrap();
            let mut table = small_table();
            let mut searcher = Searcher::new(config, &[]);
            if with_table {
                searcher.table = Some(&mut table);
            }
            let root = searcher.deepen(&pos, depth, &mut |_| {});
            let found: Vec<String> = root.lines.iter().map(|l| l[0].to_uci()).collect();
            assert_eq!(
                (found, root.score, searcher.nodes),
                (moves.iter().map(|m| m.to_string()).collect(), score, nodes),
                "{fen} at depth {depth}"
            );
        }
    }

    fn best_uci(fen: &str, depth: u8) -> String {
        search_fen(fen, depth).best_move.unwrap().to_uci()
    }

    #[test]
    fn takes_a_free_queen() {
        assert_eq!(best_uci("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 1), "d1d5");
    }

    #[test]
    fn does_not_take_a_defended_pawn_with_the_queen() {
        // Qxd5 wins a pawn but loses the queen to exd5 one ply later.
        let result = search_fen("4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1", 2);
        assert_ne!(result.best_move.unwrap().to_uci(), "d1d5");
        assert_eq!(result.score, 900 - 200);
    }

    #[test]
    fn finds_mate_in_one() {
        // Back-rank mate: Ra8#.
        let result = search_fen("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3);
        assert_eq!(result.best_move.unwrap().to_uci(), "a1a8");
        assert_eq!(result.score, MATE - 1);
        assert_eq!(mate_in(result.score), Some(1));
    }

    #[test]
    fn checkmate_and_stalemate_have_no_move() {
        let mated = search_fen("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", 3);
        assert_eq!((mated.best_move, mated.score), (None, -MATE));
        let stalemate = search_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 3);
        assert_eq!((stalemate.best_move, stalemate.score), (None, 0));
    }

    #[test]
    fn avoids_stalemating_when_winning() {
        // Qf7 stalemates; any other safe queen move keeps the win.
        let result = search_fen("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1", 2);
        assert_ne!(result.best_move.unwrap().to_uci(), "f1f7");
        assert!(result.score > 0);
    }

    #[test]
    fn without_alpha_beta_nodes_match_perft() {
        // With no pruning, the search visits every position up to its
        // depth: the perft counts at depths 1, 2 and 3 added together.
        let pos = Position::from_fen(crate::position::DEFAULT_FEN).unwrap();
        let config = EngineConfig {
            quiescence: false,
            ..without_alpha_beta()
        };
        let mut searcher = Searcher::new(&config, &[]);
        searcher.best_moves(&pos, 3);
        assert_eq!(searcher.nodes, 20 + 400 + 8_902);
    }

    #[test]
    fn alpha_beta_finds_the_same_moves_with_fewer_nodes() {
        // Pruning must not change the result: the same score and the same
        // set of equally best moves, on positions of every kind.
        let positions = [
            crate::position::DEFAULT_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "4rrk1/pp1n3p/3q2pQ/2p1pb2/2PP4/2P3N1/P2B2PP/4RRK1 b - - 7 19",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
            "4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1",
        ];
        for fen in positions {
            let pos = Position::from_fen(fen).unwrap();
            for depth in 1..=3 {
                let mut plain = Searcher::new(&without_alpha_beta(), &[]);
                let mut pruned = Searcher::new(&material_only(), &[]);
                assert_eq!(
                    plain.best_moves(&pos, depth),
                    pruned.best_moves(&pos, depth),
                    "{fen} at depth {depth}"
                );
                assert!(pruned.nodes <= plain.nodes, "{fen} at depth {depth}");
            }
        }
    }

    #[test]
    fn node_counts_and_results_are_pinned() {
        // Scores, equally best moves and node counts of the whole search,
        // iterative deepening included. The moves and scores were taken
        // before iterative deepening (S1.1) and must never change with it;
        // the node counts now include the shallower rounds. Without
        // quiescence (S2.2), as before it.
        let cases: [(&str, u8, &[&str], Score, u64); 8] = [
            (
                crate::position::DEFAULT_FEN,
                4,
                &[
                    "a2a3", "b2b3", "c2c3", "d2d3", "e2e3", "f2f3", "g2g3", "h2h3", "a2a4", "b2b4",
                    "c2c4", "d2d4", "e2e4", "f2f4", "g2g4", "h2h4", "b1a3", "b1c3", "g1f3", "g1h3",
                ],
                0,
                12_752,
            ),
            // Checkmate and stalemate at the root.
            ("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", 3, &[], -MATE, 0),
            ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 3, &[], 0, 0),
            // Mate inside the tree: Ra8# is found at the second ply.
            (
                "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
                4,
                &["a1a8"],
                MATE - 1,
                1_057,
            ),
            // Stalemate inside the tree: Qf7 would stalemate, but Qf8# mates.
            ("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1", 2, &["f1f8"], MATE - 1, 78),
            // White's king must deal with the rook's check on e-file.
            (
                "4r1k1/8/8/8/8/8/3P4/R3K3 w Q - 0 1",
                4,
                &["e1f2"],
                100,
                1_303,
            ),
            // The knight on e2 is pinned to its king.
            (
                "4r1k1/8/8/8/8/8/4N3/4K3 w - - 0 1",
                4,
                &["e1d1", "e1f1", "e1d2", "e1f2"],
                -180,
                1_611,
            ),
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                3,
                &["e2a6"],
                330,
                2_442,
            ),
        ];
        check_pins(&without_quiescence(), false, &cases);
    }

    #[test]
    fn node_counts_and_results_with_a_table_are_pinned() {
        // The same positions as above, searched with a transposition table:
        // the moves and scores are the same here, with fewer nodes. Without
        // quiescence (S2.2), as before it.
        let cases: [(&str, u8, &[&str], Score, u64); 8] = [
            (
                crate::position::DEFAULT_FEN,
                4,
                &[
                    "a2a3", "b2b3", "c2c3", "d2d3", "e2e3", "f2f3", "g2g3", "h2h3", "a2a4", "b2b4",
                    "c2c4", "d2d4", "e2e4", "f2f4", "g2g4", "h2h4", "b1a3", "b1c3", "g1f3", "g1h3",
                ],
                0,
                12_133,
            ),
            // Checkmate and stalemate at the root.
            ("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", 3, &[], -MATE, 0),
            ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 3, &[], 0, 0),
            // Mate inside the tree: Ra8# is found at the second ply.
            (
                "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
                4,
                &["a1a8"],
                MATE - 1,
                902,
            ),
            // Stalemate inside the tree: Qf7 would stalemate, but Qf8# mates.
            ("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1", 2, &["f1f8"], MATE - 1, 78),
            // White's king must deal with the rook's check on e-file.
            (
                "4r1k1/8/8/8/8/8/3P4/R3K3 w Q - 0 1",
                4,
                &["e1f2"],
                100,
                1_233,
            ),
            // The knight on e2 is pinned to its king.
            (
                "4r1k1/8/8/8/8/8/4N3/4K3 w - - 0 1",
                4,
                &["e1d1", "e1f1", "e1d2", "e1f2"],
                -180,
                1_536,
            ),
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                3,
                &["e2a6"],
                330,
                2_442,
            ),
        ];
        check_pins(&without_quiescence(), true, &cases);
    }

    #[test]
    fn node_counts_and_results_with_piece_square_tables_are_pinned() {
        // The default settings from S3.1 to S6.1: the tables on, with
        // quiescence search and a table, without null-move pruning. The
        // start position no longer has 20 equal moves.
        let cases: [(&str, u8, &[&str], Score, u64); 3] = [
            (crate::position::DEFAULT_FEN, 4, &["b1c3", "g1f3"], 0, 4551),
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                3,
                &["e2a6"],
                50,
                14_937,
            ),
            (
                "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
                4,
                &["b4f4"],
                70,
                2_228,
            ),
        ];
        check_pins(&with_tables(), true, &cases);
    }

    #[test]
    fn node_counts_and_results_with_null_move_pruning_are_pinned() {
        // The default settings since S6.1: the same positions as above,
        // with null-move pruning. The second is searched one ply deeper:
        // at depth 3 the root's children are at depth 2, too shallow for a
        // null move, so it would search exactly as without.
        let cases: [(&str, u8, &[&str], Score, u64); 3] = [
            (crate::position::DEFAULT_FEN, 4, &["b1c3", "g1f3"], 0, 3338),
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                4,
                &["e2a6"],
                50,
                41_857,
            ),
            (
                "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
                4,
                &["b4f4"],
                70,
                1937,
            ),
        ];
        check_pins(&EngineConfig::default(), true, &cases);
    }

    /// Searches `fen` to `depth` with a fresh table and `config`: the best
    /// moves, the score, the nodes and how many null searches were started.
    fn search_counting(
        fen: &str,
        depth: u8,
        config: &EngineConfig,
    ) -> (Vec<String>, Score, u64, u64) {
        let pos = Position::from_fen(fen).unwrap();
        let mut table = small_table();
        let mut searcher = Searcher::new(config, &[]);
        searcher.table = Some(&mut table);
        let root = searcher.deepen(&pos, depth, &mut |_| {});
        let moves = root.lines.iter().map(|l| l[0].to_uci()).collect();
        (moves, root.score, searcher.nodes, searcher.null_searches)
    }

    #[test]
    fn null_move_pruning_saves_nodes_and_keeps_the_move() {
        // An endgame from `bench` where Black is ahead, so many positions
        // in the tree are already good enough for the side to move: about a
        // quarter of the nodes, the same move and score.
        let fen = "4k2r/1pb2ppp/1p2p3/1R1p4/3P4/2r1PN2/P4PPP/1R4K1 b - - 3 22";
        let (moves_off, score_off, nodes_off, nulls_off) = search_counting(fen, 6, &with_tables());
        let (moves_on, score_on, nodes_on, nulls_on) =
            search_counting(fen, 6, &EngineConfig::default());
        assert_eq!(nulls_off, 0);
        assert!(nulls_on > 0);
        assert_eq!((moves_on, score_on), (moves_off, score_off));
        assert!(
            nodes_on * 2 < nodes_off,
            "{nodes_on} with null-move pruning, {nodes_off} without (score {score_off})"
        );
    }

    #[test]
    fn no_null_move_with_only_king_and_pawns() {
        // Blocked pawns: no promotion can bring a piece back, so no null
        // search is ever tried, and the search is exactly as without.
        let fen = "8/8/3k4/1p1p4/1P1P4/3K4/8/8 w - - 0 1";
        let on = search_counting(fen, 7, &EngineConfig::default());
        assert_eq!(on.3, 0);
        let off = search_counting(fen, 7, &with_tables());
        assert_eq!((on.0, on.1, on.2), (off.0, off.1, off.2));
    }

    #[test]
    fn null_move_guards() {
        let config = EngineConfig::default();
        let try_null = |fen: &str, depth: u8, config: &EngineConfig| {
            let pos = Position::from_fen(fen).unwrap();
            let mut searcher = Searcher::new(config, &[]);
            searcher.pv.resize_with(usize::from(depth) + 2, Vec::new);
            // The lowest beta: every evaluation reaches it.
            let cut = searcher.null_move_cutoff(&pos, depth, 1, -MATE + 1);
            (cut, searcher.null_searches)
        };
        // A normal middlegame at depth 3 tries it, and passing holds.
        let middlegame = "r1bq1r1k/b1p1npp1/p2p3p/1p6/3PP3/1B2NN2/PP3PPP/R2Q1RK1 w - - 1 16";
        assert_eq!(try_null(middlegame, 3, &config), (true, 1));
        // Not at depth 2, nor with the option off.
        assert_eq!(try_null(middlegame, 2, &config), (false, 0));
        assert_eq!(try_null(middlegame, 3, &with_tables()), (false, 0));
        // Not in check: White's king is checked by the bishop on b4.
        let in_check = "rnbqk1nr/pppp1ppp/8/4p3/1b1P4/5N2/PPP1PPPP/RNBQKB1R w KQkq - 2 3";
        assert_eq!(try_null(in_check, 5, &config), (false, 0));
        // Not with only king and pawns, even with a queen on the other side.
        let pawns_only = "3qk3/8/8/8/8/8/PPP5/4K3 w - - 0 1";
        assert_eq!(try_null(pawns_only, 5, &config), (false, 0));
        // Not when the evaluation is below beta: White is a queen down.
        let pos = Position::from_fen("3qk3/8/8/8/8/8/PPP5/3RK3 w - - 0 1").unwrap();
        let mut searcher = Searcher::new(&config, &[]);
        searcher.pv.resize_with(8, Vec::new);
        assert!(!searcher.null_move_cutoff(&pos, 5, 1, 0));
        assert_eq!(searcher.null_searches, 0);
    }

    #[test]
    fn null_move_off_searches_as_before() {
        // With `NullMove` off, the default settings search exactly as the
        // pins before S6.1 (see the pins with piece-square tables above).
        let fen = crate::position::DEFAULT_FEN;
        assert_eq!(
            search_counting(fen, 4, &with_tables()),
            (vec!["b1c3".to_string(), "g1f3".to_string()], 0, 4551, 0)
        );
    }

    #[test]
    fn node_counts_and_results_with_quiescence_are_pinned() {
        // The same positions with quiescence search (the default since
        // S2.2), without a table.
        let cases: [(&str, u8, &[&str], Score, u64); 8] = [
            (
                crate::position::DEFAULT_FEN,
                4,
                &[
                    "a2a3", "b2b3", "c2c3", "d2d3", "e2e3", "f2f3", "g2g3", "h2h3", "a2a4", "b2b4",
                    "c2c4", "d2d4", "e2e4", "f2f4", "g2g4", "h2h4", "b1a3", "b1c3", "g1f3", "g1h3",
                ],
                0,
                12_682,
            ),
            ("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", 3, &[], -MATE, 0),
            ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 3, &[], 0, 0),
            (
                "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
                4,
                &["a1a8"],
                MATE - 1,
                1_138,
            ),
            ("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1", 2, &["f1f8"], MATE - 1, 78),
            // Kd1 and Kf1 now score as well as Kf2: at the end of the line
            // the exchanges on the e-file are played out.
            (
                "4r1k1/8/8/8/8/8/3P4/R3K3 w Q - 0 1",
                4,
                &["e1d1", "e1f1", "e1f2"],
                100,
                1_542,
            ),
            (
                "4r1k1/8/8/8/8/8/4N3/4K3 w - - 0 1",
                4,
                &["e1d1", "e1f1", "e1d2", "e1f2"],
                -180,
                1_723,
            ),
            // Bxa6 still, but no longer worth +330: the recapture is seen.
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                3,
                &["e2a6"],
                10,
                8_002,
            ),
        ];
        check_pins(&material_only(), false, &cases);
    }

    #[test]
    fn node_counts_and_results_with_quiescence_and_a_table_are_pinned() {
        let cases: [(&str, u8, &[&str], Score, u64); 8] = [
            (
                crate::position::DEFAULT_FEN,
                4,
                &[
                    "a2a3", "b2b3", "c2c3", "d2d3", "e2e3", "f2f3", "g2g3", "h2h3", "a2a4", "b2b4",
                    "c2c4", "d2d4", "e2e4", "f2f4", "g2g4", "h2h4", "b1a3", "b1c3", "g1f3", "g1h3",
                ],
                0,
                11_943,
            ),
            ("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", 3, &[], -MATE, 0),
            ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 3, &[], 0, 0),
            (
                "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
                4,
                &["a1a8"],
                MATE - 1,
                948,
            ),
            ("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1", 2, &["f1f8"], MATE - 1, 78),
            // Kd1 and Kf1 now score as well as Kf2: at the end of the line
            // the exchanges on the e-file are played out.
            (
                "4r1k1/8/8/8/8/8/3P4/R3K3 w Q - 0 1",
                4,
                &["e1d1", "e1f1", "e1f2"],
                100,
                1_421,
            ),
            (
                "4r1k1/8/8/8/8/8/4N3/4K3 w - - 0 1",
                4,
                &["e1d1", "e1f1", "e1d2", "e1f2"],
                -180,
                1_607,
            ),
            // Bxa6 still, but no longer worth +330: the recapture is seen.
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                3,
                &["e2a6"],
                10,
                8_002,
            ),
        ];
        check_pins(&material_only(), true, &cases);
    }

    #[test]
    fn does_not_win_a_defended_pawn_on_the_last_ply() {
        // Qxd5 is the last move of a depth-1 search. Without quiescence the
        // pawn looks won (the recapture exd5 lies beyond the horizon); with
        // it, the queen is seen to be lost, and the queen stays out.
        let fen = "4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1";
        let pos = Position::from_fen(fen).unwrap();
        let mut rng = fastrand::Rng::with_seed(1);
        let blind = search(&pos, &[], 1, &without_quiescence(), None, &mut rng);
        assert_eq!(blind.best_move.unwrap().to_uci(), "d1d5");
        let seeing = search(&pos, &[], 1, &material_only(), None, &mut rng);
        assert_ne!(seeing.best_move.unwrap().to_uci(), "d1d5");
        assert!(seeing.score < blind.score);
        // The same for a defended knight: Rxe5 drops the rook to dxe5.
        let fen = "4k3/8/3p4/4n3/8/8/8/4RK2 w - - 0 1";
        let pos = Position::from_fen(fen).unwrap();
        let blind = search(&pos, &[], 1, &without_quiescence(), None, &mut rng);
        assert_eq!(blind.best_move.unwrap().to_uci(), "e1e5");
        let seeing = search(&pos, &[], 1, &material_only(), None, &mut rng);
        assert_ne!(seeing.best_move.unwrap().to_uci(), "e1e5");
    }

    #[test]
    fn quiescence_off_searches_no_further_than_the_depth() {
        // Depth 1 without quiescence visits exactly the legal moves.
        let pos = Position::from_fen(crate::position::DEFAULT_FEN).unwrap();
        let mut searcher = Searcher::new(&without_quiescence(), &[]);
        searcher.best_moves(&pos, 1);
        assert_eq!(searcher.nodes, 20);
        // With it, the captures after the moves are visited too.
        let pos = Position::from_fen("4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1").unwrap();
        let mut off = Searcher::new(&without_quiescence(), &[]);
        let mut on = Searcher::new(&material_only(), &[]);
        off.best_moves(&pos, 1);
        on.best_moves(&pos, 1);
        assert!(on.nodes > off.nodes);
    }

    /// Positions of every kind for comparing two searches: openings,
    /// middlegames, endgames, mates and draws by repetition or the 50-move
    /// rule inside the tree.
    const MIXED_POSITIONS: [&str; 10] = [
        crate::position::DEFAULT_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "4rrk1/pp1n3p/3q2pQ/2p1pb2/2PP4/2P3N1/P2B2PP/4RRK1 b - - 7 19",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r1bq1r1k/b1p1npp1/p2p3p/1p6/3PP3/1B2NN2/PP3PPP/R2Q1RK1 w - - 1 16",
        "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
        "7k/8/6K1/8/8/8/8/5Q2 w - - 0 1",
        "4r1k1/8/8/8/8/8/4N3/4K3 w - - 0 1",
        "4k3/8/8/8/8/8/8/3QK3 w - - 97 80",
        "7k/6Q1/6K1/8/8/8/8/8 b - - 0 1",
    ];

    #[test]
    fn iterative_deepening_finds_what_one_direct_search_finds() {
        // At every depth, the same score and the same equally best moves, in
        // the same order, as one search straight to that depth; and with any
        // seed, `search` returns the move and score that picking from the
        // direct search's moves gives.
        for fen in MIXED_POSITIONS {
            let pos = Position::from_fen(fen).unwrap();
            for depth in 1..=4 {
                let mut direct = Searcher::new(&material_only(), &[]);
                let (score, moves) = direct.best_moves(&pos, depth);
                let mut deepening = Searcher::new(&material_only(), &[]);
                let root = deepening.deepen(&pos, depth, &mut |_| {});
                let deepened: Vec<Move> = root.lines.iter().map(|l| l[0]).collect();
                assert_eq!((root.score, &deepened), (score, &moves), "{fen} at {depth}");
                for seed in 1..=5 {
                    let mut rng = fastrand::Rng::with_seed(seed);
                    let expected = (!moves.is_empty()).then(|| moves[rng.usize(..moves.len())]);
                    let mut rng = fastrand::Rng::with_seed(seed);
                    let config = material_only();
                    let found = search(&pos, &[], depth, &config, None, &mut rng);
                    assert_eq!(
                        (found.best_move, found.score),
                        (expected, score),
                        "{fen} at {depth}, seed {seed}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_table_finds_the_same_results_on_mixed_positions() {
        // The table may change a result (a stored score can come from a
        // deeper search, or from another path when repetitions matter), but
        // on these positions and depths it doesn't, with or without
        // alpha-beta: the same score and the same equally best moves.
        for config in [material_only(), without_alpha_beta()] {
            for fen in MIXED_POSITIONS {
                let pos = Position::from_fen(fen).unwrap();
                // Plain negamax at depth 4 would take too long for a test.
                let max_depth = if config.alpha_beta { 4 } else { 3 };
                for depth in 1..=max_depth {
                    let mut plain = Searcher::new(&config, &[]);
                    let expected = plain.deepen(&pos, depth, &mut |_| {});
                    let mut table = small_table();
                    let mut with_table = Searcher::new(&config, &[]);
                    with_table.table = Some(&mut table);
                    let found = with_table.deepen(&pos, depth, &mut |_| {});
                    let first_moves = |root: &RootSearchResult| -> Vec<Move> {
                        root.lines.iter().map(|l| l[0]).collect()
                    };
                    assert_eq!(
                        (found.score, first_moves(&found)),
                        (expected.score, first_moves(&expected)),
                        "{fen} at {depth}, alpha-beta {}",
                        config.alpha_beta
                    );
                    assert!(with_table.nodes <= plain.nodes, "{fen} at {depth}");
                }
            }
        }
    }

    #[test]
    fn a_stored_move_that_is_not_legal_here_is_ignored() {
        // A slot holding a move from another position with the same key
        // (here faked: Black's e7e5 in the start position, White to move)
        // must not be played. The search finds the same as without it.
        let pos = Position::from_fen(crate::position::DEFAULT_FEN).unwrap();
        let mut table = small_table();
        let foreign = Move::encode(
            crate::types::Square::new(52), // e7
            crate::types::Square::new(36), // e5
            crate::types::MoveFlags::DoublePawnPush,
        );
        table.store(Entry {
            key: pos.zobrist_key,
            best_move: Some(foreign),
            score: 0,
            depth: 1,
            bound: Bound::Exact,
        });
        let mut rng = fastrand::Rng::with_seed(1);
        let config = material_only();
        let found = search(&pos, &[], 3, &config, Some(&mut table), &mut rng);
        let mut rng = fastrand::Rng::with_seed(1);
        let expected = search(&pos, &[], 3, &config, None, &mut rng);
        assert_eq!(
            (found.best_move, found.score),
            (expected.best_move, expected.score)
        );
    }

    #[test]
    fn reports_every_depth_with_a_legal_principal_variation() {
        for fen in MIXED_POSITIONS {
            let pos = Position::from_fen(fen).unwrap();
            let mut reports = Vec::new();
            let mut rng = fastrand::Rng::with_seed(3);
            let mut table = small_table();
            let result = search_with_info(
                &pos,
                &[],
                4,
                &material_only(),
                Some(&mut table),
                &mut rng,
                |info| reports.push((info.depth, info.score, info.nodes, info.pv.to_vec())),
            );
            let Some(best) = result.best_move else {
                assert!(reports.is_empty(), "{fen}");
                continue;
            };
            let depths: Vec<u8> = reports.iter().map(|r| r.0).collect();
            assert_eq!(depths, [1, 2, 3, 4], "{fen}");
            let (_, score, nodes, pv) = reports.last().unwrap();
            assert_eq!((*score, *nodes, pv[0]), (result.score, result.nodes, best));
            assert!(reports.windows(2).all(|w| w[0].2 < w[1].2), "{fen}");
            for (depth, _, _, pv) in &reports {
                // Each line is legal and no longer than its depth.
                assert!(!pv.is_empty() && pv.len() <= usize::from(*depth), "{fen}");
                let mut p = pos;
                for m in pv {
                    assert!(legal_moves(&p).contains(m), "{fen}: {pv:?}");
                    p = p.make_move(*m);
                }
            }
        }
    }

    #[test]
    fn the_principal_variation_shows_the_mate() {
        // Ra8# ends the game, so the line stops there although the search
        // went three half-moves deep.
        let mut rng = fastrand::Rng::with_seed(1);
        let pos = Position::from_fen("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1").unwrap();
        let mut last = Vec::new();
        let config = material_only();
        search_with_info(
            &pos,
            &[],
            3,
            &config,
            Some(&mut small_table()),
            &mut rng,
            |info| last = info.pv.iter().map(|m| m.to_uci()).collect(),
        );
        assert_eq!(last, ["a1a8"]);
    }

    #[test]
    fn same_seed_same_move() {
        let fen = crate::position::DEFAULT_FEN;
        assert_eq!(best_uci(fen, 2), best_uci(fen, 2));
    }

    #[test]
    fn mate_in_converts_plies_to_moves() {
        assert_eq!(mate_in(MATE - 1), Some(1));
        assert_eq!(mate_in(MATE - 3), Some(2));
        assert_eq!(mate_in(-(MATE - 2)), Some(-1));
        assert_eq!(mate_in(-MATE), Some(0));
        assert_eq!(mate_in(500), None);
    }

    /// Searches `fen` after playing `moves`, with the game history they make.
    fn search_after(fen: &str, moves: &[&str], depth: u8) -> SearchResult {
        let mut pos = Position::from_fen(fen).unwrap();
        let mut history = Vec::new();
        for text in moves {
            let m = legal_moves(&pos)
                .into_iter()
                .find(|m| m.to_uci() == *text)
                .unwrap();
            history.push(pos.zobrist_key);
            pos = pos.make_move(m);
        }
        let mut rng = fastrand::Rng::with_seed(1);
        let config = material_only();
        search(
            &pos,
            &history,
            depth,
            &config,
            Some(&mut small_table()),
            &mut rng,
        )
    }

    #[test]
    fn the_losing_side_repeats_to_draw() {
        // Black is a rook down. After Kh8 Kg6 Kg8 Kh6, Black's Kh8 repeats
        // the first position and draws: the best Black can get.
        let fen = "6k1/8/7K/8/8/8/8/R7 b - - 0 1";
        let result = search_after(fen, &["g8h8", "h6g6", "h8g8", "g6h6"], 2);
        assert_eq!(result.best_move.unwrap().to_uci(), "g8h8");
        assert_eq!(result.score, 0);
    }

    #[test]
    fn the_winning_side_avoids_repeating() {
        // The same line, a move earlier: White, a rook up, won't play Kh6,
        // which would let Black repeat.
        let fen = "6k1/8/7K/8/8/8/8/R7 b - - 0 1";
        let result = search_after(fen, &["g8h8", "h6g6", "h8g8"], 2);
        assert_ne!(result.best_move.unwrap().to_uci(), "g6h6");
        assert!(result.score > 0);
    }

    #[test]
    fn the_fifty_move_rule_scores_a_draw() {
        // White is a queen up, but any move other than a capture or pawn
        // move reaches 100 half-moves.
        let result = search_fen("4k3/8/8/8/8/8/8/3QK3 w - - 99 80", 2);
        assert_eq!(result.score, 0);
    }

    #[test]
    fn mate_on_the_hundredth_half_move_still_wins() {
        // Ra8# comes with the clock at 99: the mate counts.
        let result = search_fen("6k1/5ppp/8/8/8/8/8/R5K1 w - - 99 80", 2);
        assert_eq!(result.best_move.unwrap().to_uci(), "a1a8");
        assert_eq!(mate_in(result.score), Some(1));
    }

    /// Positions with plenty of moves, for the tests that stop a search.
    const BUSY_POSITIONS: [&str; 4] = [
        crate::position::DEFAULT_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r1bq1r1k/b1p1npp1/p2p3p/1p6/3PP3/1B2NN2/PP3PPP/R2Q1RK1 w - - 1 16",
    ];

    /// A search to [`MAX_DEPTH`] that stops after `max_nodes` nodes.
    fn node_limit(max_nodes: u64) -> Limits {
        Limits {
            max_nodes: Some(max_nodes),
            ..Limits::depth(MAX_DEPTH)
        }
    }

    /// One `on_depth_completed` call: depth, score and line.
    type Report = (u8, Score, Vec<Move>);

    /// [`search_limited`] on `pos` from the seed `seed`, without a flag,
    /// with the reports it made and the next number `rng` would give.
    fn limited(
        pos: &Position,
        limits: Limits,
        table: Option<&mut TranspositionTable>,
        seed: u64,
    ) -> (SearchResult, Vec<Report>, u64) {
        let mut rng = fastrand::Rng::with_seed(seed);
        let mut reports = Vec::new();
        let result = search_limited(
            pos,
            &[],
            limits,
            &EngineConfig::default(),
            table,
            &mut rng,
            &NEVER_INTERRUPTED,
            |info| reports.push((info.depth, info.score, info.pv.to_vec())),
        );
        (result, reports, rng.u64(..))
    }

    /// [`limited`] for a search to `depth` with no other limit.
    fn full(
        pos: &Position,
        depth: u8,
        table: Option<&mut TranspositionTable>,
        seed: u64,
    ) -> (SearchResult, Vec<Report>, u64) {
        limited(pos, Limits::depth(depth), table, seed)
    }

    #[test]
    fn the_node_limit_is_exact() {
        for fen in BUSY_POSITIONS {
            let pos = Position::from_fen(fen).unwrap();
            for max_nodes in [1, 2, 100, 2_047, 2_048, 2_049, 4_096, 10_000, 54_321] {
                let (result, _, _) = limited(&pos, node_limit(max_nodes), None, 1);
                assert_eq!(result.nodes, max_nodes, "{fen}");
                let mut table = small_table();
                let (result, _, _) = limited(&pos, node_limit(max_nodes), Some(&mut table), 1);
                assert_eq!(result.nodes, max_nodes, "{fen}, with a table");
            }
        }
    }

    #[test]
    fn a_stop_inside_quiescence_returns_at_once_and_stores_nothing() {
        // White has captures here, so quiescence search has nodes to count.
        let pos = Position::from_fen(BUSY_POSITIONS[1]).unwrap();
        let config = EngineConfig::default();
        let limits = node_limit(1);
        // In quiescence itself: its first capture is the first node.
        let mut searcher = Searcher::new(&config, &[]);
        searcher.set_limits(&limits, &NEVER_INTERRUPTED);
        assert_eq!(searcher.quiescence(&pos, -INFINITY, INFINITY), 0);
        assert!(searcher.stopped && searcher.nodes == 1);
        // At depth 0 negamax counts the position, then quiescence the
        // first capture, and the stop comes back through negamax.
        let mut searcher = Searcher::new(&config, &[]);
        searcher.set_limits(&node_limit(2), &NEVER_INTERRUPTED);
        searcher.pv.resize_with(1, Vec::new);
        assert_eq!(searcher.negamax(&pos, 0, 0, -INFINITY, INFINITY, true), 0);
        assert!(searcher.stopped && searcher.nodes == 2);
        // At depth 1: the position, its first child at depth 0, then that
        // child's first capture. Neither the position nor any child is
        // stored, though the search had begun both.
        let mut table = small_table();
        let mut searcher = Searcher::new(&config, &[]);
        searcher.table = Some(&mut table);
        searcher.set_limits(&node_limit(3), &NEVER_INTERRUPTED);
        searcher.pv.resize_with(2, Vec::new);
        assert_eq!(searcher.negamax(&pos, 1, 0, -INFINITY, INFINITY, true), 0);
        assert!(searcher.stopped && searcher.nodes == 3);
        assert!(table.probe(pos.zobrist_key).is_none());
        for m in legal_moves(&pos) {
            assert!(table.probe(pos.make_move(m).zobrist_key).is_none());
        }
    }

    /// Checks that `stopped`, a search that stopped after completing some
    /// depth, answers as `full`, a search straight to that depth: the same
    /// move, score and random draws, the same reports for the shallower
    /// depths, and the same last report, preceded by one with that depth's
    /// first line when the move picked isn't on it.
    fn check_same_answer(
        stopped: &(SearchResult, Vec<Report>, u64),
        full: &(SearchResult, Vec<Report>, u64),
        what: &str,
    ) {
        let (result, reports, next_random) = stopped;
        let (expected, expected_reports, expected_random) = full;
        assert_eq!(
            (result.best_move, result.score, result.depth, next_random),
            (
                expected.best_move,
                expected.score,
                expected.depth,
                expected_random
            ),
            "{what}"
        );
        let shallower = expected_reports.len().saturating_sub(1);
        assert_eq!(
            reports[..shallower],
            expected_reports[..shallower],
            "{what}"
        );
        assert_eq!(reports.last(), expected_reports.last(), "{what}");
        match reports.len() - expected_reports.len() {
            0 => {}
            1 => {
                let first_line = &reports[reports.len() - 2];
                assert_eq!(first_line.0, result.depth, "{what}");
                assert_ne!(first_line.2, reports.last().unwrap().2, "{what}");
            }
            _ => panic!("{what}: too many reports"),
        }
    }

    #[test]
    fn a_stopped_search_answers_as_a_full_search_to_its_last_depth() {
        for fen in MIXED_POSITIONS {
            let pos = Position::from_fen(fen).unwrap();
            for max_nodes in [30, 500, 3_000, 20_000] {
                for seed in 1..=3 {
                    let what = format!("{fen}, {max_nodes} nodes, seed {seed}");
                    let stopped =
                        limited(&pos, node_limit(max_nodes), Some(&mut small_table()), seed);
                    let depth = stopped.0.depth;
                    if depth == 0 {
                        continue; // See `stopping_inside_depth_1_still_plays_a_move`.
                    }
                    let full = full(&pos, depth, Some(&mut small_table()), seed);
                    check_same_answer(&stopped, &full, &what);
                }
            }
        }
    }

    #[test]
    fn a_stopped_search_answers_as_a_full_search_after_a_thrown_away_depth() {
        // Both tables first get the same stopped search, so each holds
        // results from a depth that was thrown away, as on the next move of
        // a game. Then one search stops and the other goes straight to the
        // depth the first one completed.
        for fen in BUSY_POSITIONS {
            let pos = Position::from_fen(fen).unwrap();
            for (first, second) in [(2_000, 8_000), (12_000, 9_000), (20_000, 60_000)] {
                let what = format!("{fen}, {first} then {second} nodes");
                let mut a = small_table();
                let mut b = small_table();
                limited(&pos, node_limit(first), Some(&mut a), 1);
                limited(&pos, node_limit(first), Some(&mut b), 1);
                let stopped = limited(&pos, node_limit(second), Some(&mut a), 2);
                let depth = stopped.0.depth;
                assert!(depth > 0, "{what}");
                let full = full(&pos, depth, Some(&mut b), 2);
                check_same_answer(&stopped, &full, &what);
            }
        }
    }

    #[test]
    fn stopping_inside_depth_1_still_plays_a_move() {
        for fen in BUSY_POSITIONS {
            let pos = Position::from_fen(fen).unwrap();
            // Without a table: the first move in search order, with no
            // report and no random draw.
            let (result, reports, next_random) = limited(&pos, node_limit(1), None, 7);
            let mut moves = MoveList::from_moves(&legal_moves(&pos));
            order_moves(&pos, &mut moves, None);
            assert_eq!(
                (result.best_move, result.score, result.depth),
                (Some(moves[0]), 0, 0)
            );
            assert!(reports.is_empty());
            assert_eq!(next_random, fastrand::Rng::with_seed(7).u64(..));
            // With the table's move for this position: that move.
            let last = moves[moves.len() - 1];
            let mut table = small_table();
            table.store(Entry {
                key: pos.zobrist_key,
                best_move: Some(last),
                score: 0,
                depth: 1,
                bound: Bound::Exact,
            });
            let (result, _, _) = limited(&pos, node_limit(1), Some(&mut table), 7);
            assert_eq!(result.best_move, Some(last), "{fen}");
        }
    }

    #[test]
    fn the_flag_and_the_deadline_stop_at_the_next_check() {
        let pos = Position::from_fen(crate::position::DEFAULT_FEN).unwrap();
        let set = AtomicBool::new(true);
        let mut rng = fastrand::Rng::with_seed(1);
        let config = EngineConfig::default();
        let result = search_limited(
            &pos,
            &[],
            Limits::depth(MAX_DEPTH),
            &config,
            None,
            &mut rng,
            &set,
            |_| {},
        );
        assert_eq!(result.nodes, CHECK_INTERVAL);
        assert!(legal_moves(&pos).contains(&result.best_move.unwrap()));
        let passed = Limits {
            deadline: Some(Instant::now()),
            ..Limits::depth(MAX_DEPTH)
        };
        let (result, _, _) = limited(&pos, passed, None, 1);
        assert_eq!(result.nodes, CHECK_INTERVAL);
        assert!(legal_moves(&pos).contains(&result.best_move.unwrap()));
    }

    #[test]
    fn checkmate_and_stalemate_stop_with_no_move_whatever_the_limit() {
        for fen in [
            "7k/6Q1/6K1/8/8/8/8/8 b - - 0 1",
            "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
        ] {
            let pos = Position::from_fen(fen).unwrap();
            let (result, reports, _) = limited(&pos, node_limit(1), None, 1);
            assert_eq!((result.best_move, result.nodes, result.depth), (None, 0, 0));
            assert!(reports.is_empty());
        }
    }

    #[test]
    fn a_passed_soft_deadline_answers_with_the_depth_just_finished() {
        // The soft limit is checked only between depths, so depth 1 always
        // finishes, and nothing deeper starts.
        for fen in BUSY_POSITIONS {
            let pos = Position::from_fen(fen).unwrap();
            let soft = Limits {
                soft_deadline: Some(Instant::now()),
                ..Limits::depth(MAX_DEPTH)
            };
            let (result, reports, next_random) = limited(&pos, soft, None, 4);
            let full = full(&pos, 1, None, 4);
            check_same_answer(&(result, reports, next_random), &full, fen);
            assert_eq!(result.depth, 1, "{fen}");
        }
    }
}
