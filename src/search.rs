//! Search: looking ahead to find the best move (D18).
//!
//! This is plain negamax to a fixed depth: every legal move is tried, every
//! reply to it, and so on, and the leaves are scored by [`evaluate`]. There
//! is no pruning yet, so it visits every position up to the depth; alpha-beta
//! (M6.2) will skip most of them and still find the same score.
//!
//! "Negamax" is minimax written once instead of twice. Scores are always
//! from the side to move's view, so a position that is +300 for the side to
//! move is −300 for the opponent who moved into it. Each side then just
//! takes the move with the highest negated score of its reply, and the same
//! function serves both colours.

use crate::eval::{evaluate, Score};
use crate::movegen::{in_check, legal_moves};
use crate::position::Position;
use crate::types::Move;

/// The score of giving checkmate on the move. Being mated `ply` half-moves
/// from the root scores `-(MATE - ply)`, so a faster mate scores higher and
/// the engine prefers it (and delays being mated as long as it can).
pub const MATE: Score = 32_000;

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
/// move. When several moves share the best score, `rng` picks one of them,
/// so games vary while the `Seed` option can still replay them.
pub fn search(pos: &Position, depth: u8, rng: &mut fastrand::Rng) -> SearchResult {
    let depth = depth.max(1);
    let mut nodes = 0;
    let mut best_score = -Score::MAX;
    let mut best_moves = Vec::new();

    for m in legal_moves(pos) {
        let score = -negamax(&pos.make_move(m), depth - 1, 1, &mut nodes);
        if score > best_score {
            best_score = score;
            best_moves.clear();
        }
        if score == best_score {
            best_moves.push(m);
        }
    }

    if best_moves.is_empty() {
        return SearchResult {
            best_move: None,
            score: no_moves_score(pos, 0),
            nodes,
        };
    }
    SearchResult {
        best_move: Some(best_moves[rng.usize(..best_moves.len())]),
        score: best_score,
        nodes,
    }
}

/// The score of `pos` for the side to move, searched `depth` more
/// half-moves. `ply` is how far `pos` is from the root, used for mate
/// scores.
fn negamax(pos: &Position, depth: u8, ply: Score, nodes: &mut u64) -> Score {
    *nodes += 1;
    if depth == 0 {
        return evaluate(pos);
    }
    let moves = legal_moves(pos);
    if moves.is_empty() {
        return no_moves_score(pos, ply);
    }
    moves
        .into_iter()
        .map(|m| -negamax(&pos.make_move(m), depth - 1, ply + 1, nodes))
        .max()
        .expect("at least one legal move")
}

/// The score when the side to move has no legal move: checkmated if in
/// check, otherwise stalemate, which is a draw.
fn no_moves_score(pos: &Position, ply: Score) -> Score {
    if in_check(pos) {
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
            depth,
            &mut fastrand::Rng::with_seed(1),
        )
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
    fn nodes_match_perft() {
        // With no pruning, the search visits every position up to its
        // depth: the perft counts at depths 1, 2 and 3 added together.
        let result = search_fen(crate::position::DEFAULT_FEN, 3);
        assert_eq!(result.nodes, 20 + 400 + 8_902);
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
}
