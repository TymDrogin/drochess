//! Draw rules that need more than the board: repetition and the 50-move
//! rule (D20).

use super::Position;

/// Half-moves without a capture or pawn move after which the game is drawn
/// (the 50-move rule counts moves by both sides).
pub const FIFTY_MOVE_LIMIT: u8 = 100;

impl Position {
    /// How many times this position appeared earlier in `history`, the
    /// Zobrist keys of the positions before it, oldest first.
    ///
    /// Two positions are the same when their keys match: the key covers the
    /// pieces, the side to move, castling rights and the en passant square,
    /// just as the repetition rule does. Only some keys need checking:
    /// - only every second one, where the same side was to move;
    /// - not the one just two half-moves back, since the side to move can't
    ///   return to the same position with a single move of each side;
    /// - no further back than the last capture or pawn move (the half-move
    ///   clock), since those can't be undone, so nothing earlier can repeat.
    ///
    /// Stockfish's `Position::is_draw` walks the history the same way.
    pub fn repetitions(&self, history: &[u64]) -> usize {
        let reach = (self.half_move_clock as usize).min(history.len());
        (4..=reach)
            .step_by(2)
            .filter(|&back| history[history.len() - back] == self.zobrist_key)
            .count()
    }

    /// Whether the 50-move rule has been reached. A checkmate delivered on
    /// that very move still counts as a mate, so the caller checks that
    /// first.
    pub fn fifty_move_rule_reached(&self) -> bool {
        self.half_move_clock >= FIFTY_MOVE_LIMIT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::DEFAULT_FEN;

    /// Plays UCI moves from `fen`, returning the final position and the keys
    /// of the positions before it.
    fn play(fen: &str, moves: &[&str]) -> (Position, Vec<u64>) {
        let mut pos = Position::from_fen(fen).unwrap();
        let mut history = Vec::new();
        for text in moves {
            let m = crate::movegen::legal_moves(&pos)
                .into_iter()
                .find(|m| m.to_uci() == *text)
                .unwrap();
            history.push(pos.zobrist_key);
            pos = pos.make_move(m);
        }
        (pos, history)
    }

    const KNIGHTS_OUT_AND_BACK: [&str; 4] = ["g1f3", "g8f6", "f3g1", "f6g8"];

    #[test]
    fn knights_out_and_back_repeat_the_start() {
        let (pos, history) = play(DEFAULT_FEN, &KNIGHTS_OUT_AND_BACK);
        assert_eq!(pos.repetitions(&history), 1);
        let twice: Vec<&str> = KNIGHTS_OUT_AND_BACK.repeat(2);
        let (pos, history) = play(DEFAULT_FEN, &twice);
        assert_eq!(pos.repetitions(&history), 2);
    }

    #[test]
    fn a_different_side_to_move_is_no_repetition() {
        // The queen's triangle a1-a2-b2-a1 takes three moves, the king's
        // trip two: the same pieces as at the start, but Black to move.
        let fen = "4k3/8/8/8/8/8/8/Q3K3 w - - 0 1";
        let (pos, history) = play(fen, &["a1a2", "e8d8", "a2b2", "d8e8", "b2a1"]);
        assert_eq!(pos.board, Position::from_fen(fen).unwrap().board);
        assert_eq!(pos.repetitions(&history), 0);
    }

    #[test]
    fn a_pawn_move_ends_the_search_for_repeats() {
        // The start position appears in the history, but the clock says a
        // pawn moved since, so it isn't looked at.
        let (mut pos, history) = play(DEFAULT_FEN, &KNIGHTS_OUT_AND_BACK);
        pos.half_move_clock = 2;
        assert_eq!(pos.repetitions(&history), 0);
    }

    #[test]
    fn fifty_move_rule_at_100_half_moves() {
        let pos = Position::from_fen("4k3/8/8/8/8/8/8/4K2R w - - 99 80").unwrap();
        assert!(!pos.fifty_move_rule_reached());
        let pos = Position::from_fen("4k3/8/8/8/8/8/8/4K2R w - - 100 80").unwrap();
        assert!(pos.fifty_move_rule_reached());
    }
}
