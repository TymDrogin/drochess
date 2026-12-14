//! Castling squares and the squares that must be empty to castle.

use crate::types::Bitboard;

// Every table is indexed by side: `[White, Black]`. The values are square
// indices (e1 = 4, e8 = 60, ...); see `types::geometry` for the mapping.

/// The kings' starting squares: e1 and e8.
pub const CASTLING_KING_START_INDEX: [u8; 2] = [4, 60];
/// The king's-side rooks' starting squares: h1 and h8.
pub const CASTLING_ROOK_KINGSIDE_START_INDEX: [u8; 2] = [7, 63];
/// The queen's-side rooks' starting squares: a1 and a8.
pub const CASTLING_ROOK_QUEENSIDE_START_INDEX: [u8; 2] = [0, 56];

/// Where the king lands when castling king's side: g1 and g8.
pub const CASTLING_KING_KINGSIDE_END_INDEX: [u8; 2] = [6, 62];
/// Where the rook lands when castling king's side: f1 and f8.
pub const CASTLING_ROOK_KINGSIDE_END_INDEX: [u8; 2] = [5, 61];

/// Where the king lands when castling queen's side: c1 and c8.
pub const CASTLING_KING_QUEENSIDE_END_INDEX: [u8; 2] = [2, 58];
/// Where the rook lands when castling queen's side: d1 and d8.
pub const CASTLING_ROOK_QUEENSIDE_END_INDEX: [u8; 2] = [3, 59];

/// Squares that must be empty to castle king's side: f1, g1 (f8, g8 for Black).
pub const CASTLING_KINGSIDE_OCCUPANCY_MASK: [Bitboard; 2] = [
    Bitboard::new(1 << 5 | 1 << 6),
    Bitboard::new(1 << 61 | 1 << 62),
];
/// Squares that must be empty to castle queen's side: b1, c1, d1 (b8, c8, d8
/// for Black). b1 must be empty for the rook to pass, but unlike c1 and d1 it
/// may be attacked, since the king never crosses it.
pub const CASTLING_QUEENSIDE_OCCUPANCY_MASK: [Bitboard; 2] = [
    Bitboard::new(1 << 1 | 1 << 2 | 1 << 3),
    Bitboard::new(1 << 57 | 1 << 58 | 1 << 59),
];
