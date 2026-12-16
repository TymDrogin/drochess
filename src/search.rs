//! Search: looking ahead to find the best move (D18).
//!
//! Negamax to a fixed depth with alpha-beta pruning: every legal move is
//! tried (the lazy legality check: legality is checked as each move is made, so a move that a cutoff
//! skips costs nothing), every reply to it, and so on, the leaves are scored by
//! [`evaluate`], and branches that can't change the result are skipped.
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
//! Draws (D20): a position that repeats one earlier in the game or in the
//! search line, or that reaches the 50-move rule, scores 0. Counting the
//! first repeat as a draw, as Stockfish does inside its search, is enough:
//! if repeating is good for one side once, it will be again.

use crate::config::EngineConfig;
use crate::eval::{evaluate, Score};
use crate::movegen::{is_in_check, legal_moves, make_move_if_legal, pseudo_legal_moves};
use crate::position::Position;
use crate::types::Move;

/// The score of giving checkmate on the move. Being mated `ply` half-moves
/// from the root scores `-(MATE - ply)`, so a faster mate scores higher and
/// the engine prefers it (and delays being mated as long as it can).
pub const MATE: Score = 32_000;

/// Above every real score, mates included: the bounds of a full window.
const INFINITY: Score = MATE + 1;

/// Scores within this many plies of [`MATE`] are mate scores. No search
/// gets anywhere near this deep.
const MAX_MATE_PLY: Score = 256;

/// What a search found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchResult {
    /// The move to play, or `None` when there is no legal move.
    pub best_move: Option<Move>,
    /// The position's score for the side to move, from the search.
    pub score: Score,
    /// Positions visited: every position reached by a move, leaves included.
    pub nodes: u64,
}

/// Searches `pos` to `depth` half-moves (at least 1) and returns the best
/// move. `history` holds the Zobrist keys of the game's earlier positions,
/// oldest first, for repetitions. When several moves share the best score,
/// `rng` picks one of them, so games vary while the `Seed` option can still
/// replay them.
pub fn search(
    pos: &Position,
    history: &[u64],
    depth: u8,
    config: &EngineConfig,
    rng: &mut fastrand::Rng,
) -> SearchResult {
    search_with_info(pos, history, depth, config, rng, |_| {})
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
/// The result is the same as one search straight to `depth`: the root
/// keeps searching every move with a window one below the best score so
/// far, so its score and its set of equally best moves don't depend on the
/// order in which the moves are tried, and `rng` is drawn once, at the end,
/// from the tied moves in move-generation order.
pub fn search_with_info(
    pos: &Position,
    history: &[u64],
    depth: u8,
    config: &EngineConfig,
    rng: &mut fastrand::Rng,
    mut on_depth_completed: impl FnMut(&DepthInfo),
) -> SearchResult {
    let depth = depth.max(1);
    let mut searcher = Searcher::new(config, history);
    let root = searcher.iterative_deepening(pos, depth, &mut on_depth_completed);
    if root.lines.is_empty() {
        return SearchResult {
            best_move: None,
            score: root.score,
            nodes: searcher.nodes,
        };
    }
    let pv = &root.lines[rng.usize(..root.lines.len())];
    on_depth_completed(&DepthInfo {
        depth,
        score: root.score,
        nodes: searcher.nodes,
        pv,
    });
    SearchResult {
        best_move: Some(pv[0]),
        score: root.score,
        nodes: searcher.nodes,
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

/// The state of one search: the settings it reads, the nodes counted, and
/// the keys of every position before the current one: the game's, then the
/// search line's, which grows and shrinks as the search goes down and up.
struct Searcher {
    alpha_beta: bool,
    nodes: u64,
    history: Vec<u64>,
    /// The principal variation of the node at each ply, rebuilt as the
    /// search goes: `pv[ply]` is the best line found so far from the
    /// position `ply` half-moves below the root (a "triangular" PV table).
    pv: Vec<Vec<Move>>,
}

impl Searcher {
    fn new(config: &EngineConfig, history: &[u64]) -> Self {
        Self {
            alpha_beta: config.alpha_beta,
            nodes: 0,
            history: history.to_vec(),
            pv: Vec::new(),
        }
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
        let score = -self.negamax(child, depth - 1, ply + 1, -beta, -alpha);
        self.history.pop();
        score
    }

    /// Iterative deepening: searches the root to depth 1, 2, … up to
    /// `depth` and returns the last round's result. Each round tries the
    /// previous round's best move first (the first of the tied ones in
    /// move-generation order), then the rest in generation order. Calls
    /// `on_depth_completed` after each depth but the last is fully
    /// searched, with the first line.
    fn iterative_deepening(
        &mut self,
        pos: &Position,
        depth: u8,
        on_depth_completed: &mut impl FnMut(&DepthInfo),
    ) -> RootSearchResult {
        let mut previous_best = None;
        for d in 1..depth {
            let root = self.search_root(pos, d, previous_best);
            let Some(line) = root.lines.first() else {
                return root; // No legal move: every depth says the same.
            };
            on_depth_completed(&DepthInfo {
                depth: d,
                score: root.score,
                nodes: self.nodes,
                pv: line,
            });
            previous_best = Some(line[0]);
        }
        self.search_root(pos, depth, previous_best)
    }

    /// [`Searcher::search_root`] in generation order, keeping only the moves: the
    /// best score and every move that reaches it.
    #[cfg(test)]
    fn best_moves(&mut self, pos: &Position, depth: u8) -> (Score, Vec<Move>) {
        let root = self.search_root(pos, depth, None);
        (root.score, root.lines.iter().map(|line| line[0]).collect())
    }

    /// The root of the search, to `depth`: see [`RootSearchResult`]. `previous_best`,
    /// when it is a legal move, is searched before the others.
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
    ) -> RootSearchResult {
        let needed = usize::from(depth) + 1;
        if self.pv.len() < needed {
            self.pv.resize_with(needed, || Vec::with_capacity(needed));
        }
        let moves = legal_moves(pos);
        let mut order: Vec<usize> = (0..moves.len()).collect();
        if let Some(i) = moves.iter().position(|&m| Some(m) == previous_best) {
            order[..=i].rotate_right(1);
        }
        let mut best_score = -INFINITY;
        // (Generation index, principal variation) of each best move.
        let mut best: Vec<(usize, Vec<Move>)> = Vec::new();
        for i in order {
            let m = moves[i];
            let alpha = if self.alpha_beta {
                best_score - 1
            } else {
                -INFINITY
            };
            let child = pos.make_move(m);
            let score = self.search_child(pos, &child, depth, 0, alpha, INFINITY);
            if score > best_score {
                best_score = score;
                best.clear();
            }
            if score == best_score {
                let mut line = Vec::with_capacity(self.pv[1].len() + 1);
                line.push(m);
                line.extend_from_slice(&self.pv[1]);
                best.push((i, line));
            }
        }
        if best.is_empty() {
            return RootSearchResult {
                score: no_moves_score(pos, 0),
                lines: Vec::new(),
            };
        }
        best.sort_unstable_by_key(|&(i, _)| i);
        RootSearchResult {
            score: best_score,
            lines: best.into_iter().map(|(_, line)| line).collect(),
        }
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

    /// The score of `pos` for the side to move, searched `depth` more
    /// half-moves. `ply` is how far `pos` is from the root, used for mate
    /// scores.
    ///
    /// The result is exact when it lies strictly between `alpha` and `beta`.
    /// At or below `alpha` it only says "no better than this", and at or above
    /// `beta` only "at least this", since the search stopped early. Those are
    /// the cases the caller discards anyway.
    fn negamax(
        &mut self,
        pos: &Position,
        depth: u8,
        ply: Score,
        mut alpha: Score,
        beta: Score,
    ) -> Score {
        self.nodes += 1;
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
            return evaluate(pos);
        }
        // Lazy legality check: each move is checked as it is made, so a move after a cutoff
        // is never checked. The order is that of `legal_moves`.
        let mut best = -INFINITY;
        let mut searched_any = false;
        for m in pseudo_legal_moves(pos) {
            let Some(child) = make_move_if_legal(pos, m) else {
                continue;
            };
            searched_any = true;
            // The child's window is ours flipped: its alpha is our -beta.
            let score = self.search_child(pos, &child, depth, ply, alpha, beta);
            best = best.max(score);
            if score > alpha {
                alpha = score;
                self.update_pv(ply, m);
            }
            if self.alpha_beta && alpha >= beta {
                break; // Cutoff: the opponent won't allow this position.
            }
        }
        if !searched_any {
            return no_moves_score(pos, ply);
        }
        best
    }
}

/// The score when the side to move has no legal move: checkmated if in
/// check, otherwise stalemate, which is a draw.
fn no_moves_score(pos: &Position, ply: Score) -> Score {
    if is_in_check(pos) {
        -(MATE - ply)
    } else {
        0
    }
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

    fn search_fen(fen: &str, depth: u8) -> SearchResult {
        search(
            &Position::from_fen(fen).unwrap(),
            &[],
            depth,
            &EngineConfig::default(),
            &mut fastrand::Rng::with_seed(1),
        )
    }

    fn without_alpha_beta() -> EngineConfig {
        EngineConfig {
            alpha_beta: false,
            ..EngineConfig::default()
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
        let mut searcher = Searcher::new(&without_alpha_beta(), &[]);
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
                let mut pruned = Searcher::new(&EngineConfig::default(), &[]);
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
        // the node counts now include the shallower rounds.
        let cases: [(&str, u8, &[&str], Score, u64); 8] = [
            (
                crate::position::DEFAULT_FEN,
                4,
                &[
                    "a2a3", "b2b3", "c2c3", "d2d3", "e2e3", "f2f3", "g2g3", "h2h3", "a2a4", "b2b4",
                    "c2c4", "d2d4", "e2e4", "f2f4", "g2g4", "h2h4", "b1a3", "b1c3", "g1f3", "g1h3",
                ],
                0,
                18_278,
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
                1_629,
            ),
            // The knight on e2 is pinned to its king.
            (
                "4r1k1/8/8/8/8/8/4N3/4K3 w - - 0 1",
                4,
                &["e1d1", "e1f1", "e1d2", "e1f2"],
                -180,
                1_725,
            ),
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                3,
                &["e2a6"],
                330,
                11_752,
            ),
        ];
        for (fen, depth, moves, score, nodes) in cases {
            let pos = Position::from_fen(fen).unwrap();
            let mut searcher = Searcher::new(&EngineConfig::default(), &[]);
            let root = searcher.iterative_deepening(&pos, depth, &mut |_| {});
            let found_score = root.score;
            let found: Vec<String> = root.lines.iter().map(|l| l[0].to_uci()).collect();
            assert_eq!(
                (found, found_score, searcher.nodes),
                (moves.iter().map(|m| m.to_string()).collect(), score, nodes),
                "{fen} at depth {depth}"
            );
        }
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
                let mut direct = Searcher::new(&EngineConfig::default(), &[]);
                let (score, moves) = direct.best_moves(&pos, depth);
                let mut deepening = Searcher::new(&EngineConfig::default(), &[]);
                let root = deepening.iterative_deepening(&pos, depth, &mut |_| {});
                let deepened: Vec<Move> = root.lines.iter().map(|l| l[0]).collect();
                assert_eq!((root.score, &deepened), (score, &moves), "{fen} at {depth}");
                for seed in 1..=5 {
                    let mut rng = fastrand::Rng::with_seed(seed);
                    let expected = (!moves.is_empty()).then(|| moves[rng.usize(..moves.len())]);
                    let mut rng = fastrand::Rng::with_seed(seed);
                    let found = search(&pos, &[], depth, &EngineConfig::default(), &mut rng);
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
    fn reports_every_depth_with_a_legal_principal_variation() {
        for fen in MIXED_POSITIONS {
            let pos = Position::from_fen(fen).unwrap();
            let mut reports = Vec::new();
            let mut rng = fastrand::Rng::with_seed(3);
            let result =
                search_with_info(&pos, &[], 4, &EngineConfig::default(), &mut rng, |info| {
                    reports.push((info.depth, info.score, info.nodes, info.pv.to_vec()))
                });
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
        search_with_info(&pos, &[], 3, &EngineConfig::default(), &mut rng, |info| {
            last = info.pv.iter().map(|m| m.to_uci()).collect()
        });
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
        search(&pos, &history, depth, &EngineConfig::default(), &mut rng)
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
}
