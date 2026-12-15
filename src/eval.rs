//! Evaluation: how good a position looks without searching further (D19).
//!
//! For now this counts material only. Piece-square tables are planned next (roadmap).
//! Scores are in centipawns (a pawn is 100) and always from the side to
//! move's point of view: positive means the side to move is better. That is
//! what negamax needs, and Stockfish and Ethereal return scores the same way.

use crate::position::Position;
use crate::types::{PieceType, Side};

/// A score in centipawns.
pub type Score = i32;

/// Piece values from Tomasz Michniewski's "Simplified Evaluation Function"
/// on the Chess Programming Wiki, whose piece-square tables are planned next (roadmap).
/// Bishops are worth a little more than knights. The king has no material
/// value: it is never captured.
pub const PIECE_VALUES: [Score; 6] = [100, 320, 330, 500, 900, 0];

const PIECE_TYPES: [PieceType; 6] = [
    PieceType::Pawn,
    PieceType::Knight,
    PieceType::Bishop,
    PieceType::Rook,
    PieceType::Queen,
    PieceType::King,
];

/// The position's score for the side to move.
pub fn evaluate(pos: &Position) -> Score {
    let white = material(pos, Side::White);
    let black = material(pos, Side::Black);
    match pos.side_to_move {
        Side::White => white - black,
        Side::Black => black - white,
    }
}

/// The total value of one side's pieces.
fn material(pos: &Position, side: Side) -> Score {
    PIECE_TYPES
        .iter()
        .map(|&pt| pos.board.get_bitboard_of(pt, side).count() as Score * PIECE_VALUES[pt as usize])
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(fen: &str) -> Score {
        evaluate(&Position::from_fen(fen).unwrap())
    }

    #[test]
    fn start_position_is_level() {
        assert_eq!(eval(crate::position::DEFAULT_FEN), 0);
    }

    #[test]
    fn score_is_from_the_side_to_moves_view() {
        // White is a queen up.
        assert_eq!(eval("4k3/8/8/8/8/8/8/3QK3 w - - 0 1"), 900);
        assert_eq!(eval("4k3/8/8/8/8/8/8/3QK3 b - - 0 1"), -900);
    }

    #[test]
    fn every_piece_type_counts() {
        // White: pawn, knight, bishop, rook, queen. Black: a lone king.
        assert_eq!(eval("4k3/8/8/8/8/8/P7/NBRQK3 w - - 0 1"), 2150);
    }
}
