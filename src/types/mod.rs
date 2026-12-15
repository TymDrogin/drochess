//! Basic vocabulary types shared by every other module (D5): squares,
//! bitboards, pieces and moves, plus the board geometry and the attack
//! tables built from them.
//!
//! Nothing here knows about a whole position; that is the job of
//! [`position`](crate::position).

pub mod attacks;
mod bitboard;
mod chess_move;
pub mod geometry;
mod magics;
mod piece;
pub mod sliders;
mod square;

pub use bitboard::Bitboard;
pub use chess_move::{Move, MoveFlags};
pub use piece::{PieceType, Side};
pub use square::Square;
