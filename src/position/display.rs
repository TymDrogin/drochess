//! Printing a position as an ASCII board.

use super::fen::piece_char;
use crate::position::Position;
use crate::types::geometry::BOARD_SIDE_LENGTH;
use crate::types::*;
use std::fmt::{self, Display};

const PRINT_METADATA: bool = true;

/// The line between ranks. Plain ASCII, like Stockfish's `d`, so the
/// columns line up in any monospace font: Unicode chess glyphs are often
/// drawn wider than one column, which made the old board drift.
const RANK_SEPARATOR: &str = " +---+---+---+---+---+---+---+---+";
const FILE_LABELS: &str = "   a   b   c   d   e   f   g   h";

impl Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Always from White's side, like Stockfish's `d` command. Pieces use
        // their FEN letters: upper case for White, lower case for Black.
        writeln!(f, "{RANK_SEPARATOR}")?;
        for rank in (0..BOARD_SIDE_LENGTH).rev() {
            write!(f, " |")?;
            for file in 0..BOARD_SIDE_LENGTH {
                let square = Square::new_from_file_rank(file as u8, rank as u8);
                let piece = match self.board.get_piece_at_square(square) {
                    Some((piece_type, side)) => piece_char(piece_type, side),
                    None => ' ',
                };
                write!(f, " {piece} |")?;
            }
            writeln!(f, " {}", rank + 1)?;
            writeln!(f, "{RANK_SEPARATOR}")?;
        }
        writeln!(f, "{FILE_LABELS}")?;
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
