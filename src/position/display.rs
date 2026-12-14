//! Printing a position as a board with Unicode pieces.

use crate::position::Position;
use crate::types::geometry::BOARD_SIDE_LENGTH;
use crate::types::*;
use std::fmt::{self, Display};

const PRINT_METADATA: bool = true;

pub const WHITE_PAWN: char = '♟';
pub const WHITE_KNIGHT: char = '♞';
pub const WHITE_BISHOP: char = '♝';
pub const WHITE_ROOK: char = '♜';
pub const WHITE_QUEEN: char = '♛';
pub const WHITE_KING: char = '♚';

pub const BLACK_PAWN: char = '♙';
pub const BLACK_KNIGHT: char = '♘';
pub const BLACK_BISHOP: char = '♗';
pub const BLACK_ROOK: char = '♖';
pub const BLACK_QUEEN: char = '♕';
pub const BLACK_KING: char = '♔';

pub const EMPTY: char = '.';

impl Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Print board
        writeln!(f, "a b c d e f g h")?;
        for rank in (0..BOARD_SIDE_LENGTH).rev() {
            for file in 0..BOARD_SIDE_LENGTH {
                // Always from White's side, like Stockfish's `d` command
                let square = Square::new_from_file_rank(file as u8, rank as u8);

                let piece_char = match self.board.get_piece_at_square(square) {
                    None => EMPTY,
                    Some((piece_type, side)) => match (piece_type, side) {
                        (PieceType::Pawn, Side::White) => WHITE_PAWN,
                        (PieceType::Knight, Side::White) => WHITE_KNIGHT,
                        (PieceType::Bishop, Side::White) => WHITE_BISHOP,
                        (PieceType::Rook, Side::White) => WHITE_ROOK,
                        (PieceType::Queen, Side::White) => WHITE_QUEEN,
                        (PieceType::King, Side::White) => WHITE_KING,

                        (PieceType::Pawn, Side::Black) => BLACK_PAWN,
                        (PieceType::Knight, Side::Black) => BLACK_KNIGHT,
                        (PieceType::Bishop, Side::Black) => BLACK_BISHOP,
                        (PieceType::Rook, Side::Black) => BLACK_ROOK,
                        (PieceType::Queen, Side::Black) => BLACK_QUEEN,
                        (PieceType::King, Side::Black) => BLACK_KING,
                    },
                };
                write!(f, "{} ", piece_char)?;
            }
            writeln!(f, "{}", rank + 1)?;
        }
        if PRINT_METADATA {
            writeln!(f)?;
            for (name, side) in [("White", Side::White), ("Black", Side::Black)] {
                let kingside = self.castling_rights.can_castle_kingside(side);
                let queenside = self.castling_rights.can_castle_queenside(side);
                let text = match (kingside, queenside) {
                    (false, false) => "None",
                    (true, false) => "Kingside",
                    (false, true) => "Queenside",
                    (true, true) => "Kingside and Queenside",
                };
                writeln!(f, "{name} castling rights: {text}")?;
            }

            // Print clocks
            write!(f, "Half move clock: {0}", self.half_move_clock)?;
            writeln!(f)?;
            write!(f, "Full move counter: {0}", self.full_move_count)?;
            writeln!(f)?;
            write!(f, "Side to move: ")?;
            match self.side_to_move {
                Side::White => writeln!(f, "White")?,
                Side::Black => writeln!(f, "Black")?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::position::Position;

    const LINE: &str = " +---+---+---+---+---+---+---+---+";

    fn board_lines(fen: &str) -> Vec<String> {
        let text = Position::from_fen(fen).unwrap().to_string();
        text.lines().take(18).map(str::to_owned).collect()
    }

    #[test]
    fn board_is_printed_from_whites_side_for_either_side_to_move() {
        for side in ["w", "b"] {
            let lines = board_lines(&format!("4k3/8/8/8/8/8/8/R3K3 {side} - - 0 1"));
            assert_eq!(lines[0], LINE, "side {side}");
            assert_eq!(
                lines[1], " |   |   |   |   | k |   |   |   | 8",
                "side {side}"
            );
            assert_eq!(
                lines[13], " |   |   |   |   |   |   |   |   | 2",
                "side {side}"
            );
            assert_eq!(
                lines[15], " | R |   |   |   | K |   |   |   | 1",
                "side {side}"
            );
            assert_eq!(lines[16], LINE, "side {side}");
            assert_eq!(lines[17], "   a   b   c   d   e   f   g   h", "side {side}");
        }
    }

    /// Every line of the grid has the same width, so the columns line up
    /// in any monospace font (Unicode chess glyphs are often wider).
    #[test]
    fn board_is_ascii_and_aligned() {
        let lines = board_lines("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1");
        assert!(lines.iter().all(|l| l.is_ascii()));
        assert!(lines[..17].iter().all(|l| l.trim_end().len() >= LINE.len()));
        assert_eq!(lines[9], " |   |   |   |   | P |   |   |   | 4");
    }
}
