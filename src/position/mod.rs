//! A whole game state: where the pieces are, whose move it is, castling
//! rights, the en passant square, the move counters and the Zobrist hash.
//!
//! [`Position`] is small (192 bytes) and `Copy`. Making a move returns
//! a new position instead of changing this one ("copy-make", D12), so there
//! is no `unmake_move` to get wrong: the search simply keeps the old copy.
//! Stockfish does the opposite (make/unmake on one board) to save copying;
//! at Drochess's size the copy is cheap and much simpler.
//!
//! - [`board`]: the piece bitboards and the square array.
//! - [`castling_rights`]: the four castling rights as bits.
//! - [`zobrist`]: the position's 64-bit hash.
//! - FEN in and out: [`Position::from_fen`] and [`Position::to_fen`].
//! - [`Position::make_move`], and the draw rules in
//!   [`Position::repetitions`] and [`Position::fifty_move_rule_reached`].

pub mod board;
pub mod castling_rights;
pub mod constants;
mod display;
mod fen;
mod make_move;
mod repetition;
pub mod zobrist;

pub use fen::{FenError, DEFAULT_FEN};
pub use repetition::FIFTY_MOVE_LIMIT;

use crate::types::{Side, Square};

use self::{board::Board, castling_rights::CastlingRights};

/// A complete chess position: everything a FEN string holds, plus its hash.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    /// Where every piece stands.
    pub board: Board,
    /// Whose turn it is.
    pub side_to_move: Side,
    /// Which castling moves are still allowed later in the game.
    pub castling_rights: CastlingRights,
    /// The square a pawn would capture onto en passant (D13). Set only when
    /// an en passant capture is actually possible, as Stockfish does, so that
    /// equal positions get equal hashes.
    pub en_passant: Option<Square>,
    /// Half-moves since the last capture or pawn move, for the 50-move rule.
    pub half_move_clock: u8,
    /// The move number, starting at 1 and increased after each Black move.
    pub full_move_count: u16,
    /// The [`zobrist`] hash of this position, kept up to date by
    /// [`make_move`](Position::make_move).
    pub zobrist_key: u64,
}
impl Position {
    /// Builds a position from its parts. The caller is responsible for
    /// `zobrist_key` matching the rest; [`Position::from_fen`] is the usual
    /// way to get a position.
    pub fn new(
        board: Board,
        side_to_move: Side,
        castling_rights: CastlingRights,
        en_passant: Option<Square>,
        half_move_clock: u8,
        full_move_count: u16,
        zobrist_key: u64,
    ) -> Self {
        Self {
            board,
            side_to_move,
            castling_rights,
            en_passant,
            half_move_clock,
            full_move_count,
            zobrist_key,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn position_size_is_the_documented_one() {
        // 128 bytes of bitboards and state, plus the 64-byte square array.
        assert_eq!(std::mem::size_of::<super::Position>(), 192);
    }
}
