//! Castling squares and the squares that must be empty to castle.

use crate::types::Bitboard;

// Castling start and end indecies for kings and rooks
// These are used to generate castling moves
pub const CASTLING_KING_START_INDEX: [u8; 2] = [4, 60]; // White and Black kings
pub const CASTLING_ROOK_KINGSIDE_START_INDEX: [u8; 2] = [7, 63]; // White and Black kingside rooks
pub const CASTLING_ROOK_QUEENSIDE_START_INDEX: [u8; 2] = [0, 56]; // White and Black queenside rooks

pub const CASTLING_KING_KINGSIDE_END_INDEX: [u8; 2] = [6, 62]; // White and Black kingside end squares
pub const CASTLING_ROOK_KINGSIDE_END_INDEX: [u8; 2] = [5, 61]; // White and Black kingside end squares

pub const CASTLING_KING_QUEENSIDE_END_INDEX: [u8; 2] = [2, 58]; // White and Black queenside end squares
pub const CASTLING_ROOK_QUEENSIDE_END_INDEX: [u8; 2] = [3, 59]; // White and Black queenside end squares

// Castling occupancy masks
// These masks are used to check if the squares between the king and rook are occupied
pub const CASTLING_KINGSIDE_OCCUPANCY_MASK: [Bitboard; 2] = [
    Bitboard::new(1 << 5 | 1 << 6),
    Bitboard::new(1 << 61 | 1 << 62),
];
pub const CASTLING_QUEENSIDE_OCCUPANCY_MASK: [Bitboard; 2] = [
    Bitboard::new(1 << 1 | 1 << 2 | 1 << 3),
    Bitboard::new(1 << 57 | 1 << 58 | 1 << 59),
];
