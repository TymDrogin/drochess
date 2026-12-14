pub mod board;
pub mod castling_rights;
pub mod constants;
mod display;
mod fen;
mod make_move;
pub mod zobrist;

pub use fen::{FenError, DEFAULT_FEN};

use crate::position::constants::PIECE_TYPES_NUM;
use crate::types::{Bitboard, PieceType, Side, Square};

use self::{board::Board, castling_rights::CastlingRights, zobrist::*};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub board: Board,
    pub side_to_move: Side,
    pub castling_rights: CastlingRights,
    /// The square a pawn would capture onto en passant (D13).
    pub en_passant: Option<Square>,
    pub half_move_clock: u8,
    pub full_move_count: u16,
    pub zobrist_key: u64,
}
impl Position {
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
