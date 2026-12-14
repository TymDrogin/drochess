//! Piece types and sides.

/// The six kinds of chess piece, without a colour.
///
/// The numbers (pawn = 0 to king = 5) index per-piece arrays, such as the
/// position's bitboards and the material values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PieceType {
    /// Pawn (0).
    Pawn,
    /// Knight (1).
    Knight,
    /// Bishop (2).
    Bishop,
    /// Rook (3).
    Rook,
    /// Queen (4).
    Queen,
    /// King (5).
    King,
}
impl PieceType {
    /// The piece type with number `i` (0 to 5).
    ///
    /// # Panics
    ///
    /// If `i` is above 5. Only engine code calls this, with numbers it made
    /// itself, so a bad value is a bug.
    pub fn from_u8(i: u8) -> Self {
        match i {
            0 => PieceType::Pawn,
            1 => PieceType::Knight,
            2 => PieceType::Bishop,
            3 => PieceType::Rook,
            4 => PieceType::Queen,
            5 => PieceType::King,
            _ => panic!("Invalid int to piece type convertion"),
        }
    }
}

/// A player's colour. White = 0 and Black = 1 index per-side arrays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Side {
    /// White, who moves first and moves up the board (north).
    White,
    /// Black, who moves down the board (south).
    Black,
}
impl Side {
    /// The other side.
    #[inline(always)]
    pub const fn opposite(self) -> Side {
        match self {
            Side::White => Side::Black,
            Side::Black => Side::White,
        }
    }
}
