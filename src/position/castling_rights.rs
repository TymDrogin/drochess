//! Castling rights: one flag bit per right (WK, WQ, BK, BQ).

use crate::types::{Side, Square};

const WHITE_KINGSIDE: u8 = 0b0001;
const WHITE_QUEENSIDE: u8 = 0b0010;
const BLACK_KINGSIDE: u8 = 0b0100;
const BLACK_QUEENSIDE: u8 = 0b1000;

/// Which way to castle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastlingSide {
    /// Towards the h-file (`O-O`).
    Kingside,
    /// Towards the a-file (`O-O-O`).
    Queenside,
}

/// The four castling rights, stored as flag bits so that each right is a
/// single bit test. The value is in `0..16`, which is also the Zobrist index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CastlingRights(u8);
impl CastlingRights {
    /// No castling rights at all.
    pub const NONE: CastlingRights = CastlingRights(0);
    /// All four rights, as at the start of a game.
    pub const ALL: CastlingRights =
        CastlingRights(WHITE_KINGSIDE | WHITE_QUEENSIDE | BLACK_KINGSIDE | BLACK_QUEENSIDE);

    /// No rights; the same as [`CastlingRights::NONE`].
    #[inline(always)]
    pub fn new() -> Self {
        Self::NONE
    }

    #[inline(always)]
    fn flag(side: Side, castling_side: CastlingSide) -> u8 {
        match (side, castling_side) {
            (Side::White, CastlingSide::Kingside) => WHITE_KINGSIDE,
            (Side::White, CastlingSide::Queenside) => WHITE_QUEENSIDE,
            (Side::Black, CastlingSide::Kingside) => BLACK_KINGSIDE,
            (Side::Black, CastlingSide::Queenside) => BLACK_QUEENSIDE,
        }
    }

    #[inline(always)]
    fn side_flags(side: Side) -> u8 {
        Self::flag(side, CastlingSide::Kingside) | Self::flag(side, CastlingSide::Queenside)
    }

    /// True when `side` still has the right to castle on `castling_side`.
    /// Having the right doesn't mean castling is possible right now: the
    /// squares between king and rook must be empty and not attacked.
    #[inline(always)]
    pub fn has(&self, side: Side, castling_side: CastlingSide) -> bool {
        self.0 & Self::flag(side, castling_side) != 0
    }
    /// True when `side` still has at least one castling right.
    #[inline(always)]
    pub fn has_any(&self, side: Side) -> bool {
        self.0 & Self::side_flags(side) != 0
    }
    /// True when `side` still has the right to castle king's side.
    #[inline(always)]
    pub fn has_kingside(&self, side: Side) -> bool {
        self.has(side, CastlingSide::Kingside)
    }
    /// True when `side` still has the right to castle queen's side.
    #[inline(always)]
    pub fn has_queenside(&self, side: Side) -> bool {
        self.has(side, CastlingSide::Queenside)
    }

    /// Grants one right (used when reading a FEN).
    #[inline(always)]
    pub fn add(&mut self, side: Side, castling_side: CastlingSide) {
        self.0 |= Self::flag(side, castling_side);
    }
    /// Takes away one right.
    #[inline(always)]
    pub fn remove(&mut self, side: Side, castling_side: CastlingSide) {
        self.0 &= !Self::flag(side, castling_side);
    }
    /// Takes away both of a side's rights.
    #[inline(always)]
    pub fn remove_side(&mut self, side: Side) {
        self.0 &= !Self::side_flags(side);
    }

    /// The four flag bits as a number 0 to 15 (the Zobrist index).
    #[inline(always)]
    pub fn as_u8(&self) -> u8 {
        self.0
    }

    /// Drops the rights a move from `from` to `to` loses: moving the king
    /// loses both of its side's rights, and moving a rook from its corner, or
    /// capturing a rook there, loses that corner's right. One table lookup
    /// per square covers every case (the Stockfish and CPW trick).
    #[inline(always)]
    pub fn update_for_move(&mut self, from: Square, to: Square) {
        self.0 &= KEPT_RIGHTS[from.get_index()] & KEPT_RIGHTS[to.get_index()];
    }
}

/// For each square, the rights that survive a move from or to it.
const KEPT_RIGHTS: [u8; 64] = {
    let mut table = [WHITE_KINGSIDE | WHITE_QUEENSIDE | BLACK_KINGSIDE | BLACK_QUEENSIDE; 64];
    table[0] &= !WHITE_QUEENSIDE; // a1
    table[4] &= !(WHITE_KINGSIDE | WHITE_QUEENSIDE); // e1
    table[7] &= !WHITE_KINGSIDE; // h1
    table[56] &= !BLACK_QUEENSIDE; // a8
    table[60] &= !(BLACK_KINGSIDE | BLACK_QUEENSIDE); // e8
    table[63] &= !BLACK_KINGSIDE; // h8
    table
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_rights_read_back_as_set() {
        let mut rights = CastlingRights::new();
        rights.add(Side::Black, CastlingSide::Kingside);
        assert!(rights.has_kingside(Side::Black));
        assert!(!rights.has_queenside(Side::Black));
        assert!(!rights.has_any(Side::White));
    }

    #[test]
    fn white_rights_do_not_leak_into_black() {
        let mut rights = CastlingRights::new();
        rights.add(Side::White, CastlingSide::Kingside);
        rights.add(Side::White, CastlingSide::Queenside);
        assert!(!rights.has_any(Side::Black));
    }

    #[test]
    fn remove_clears_only_that_right() {
        let mut rights = CastlingRights::ALL;
        rights.remove(Side::White, CastlingSide::Queenside);
        assert!(rights.has_kingside(Side::White));
        assert!(!rights.has_queenside(Side::White));
        assert!(rights.has_kingside(Side::Black));
        assert!(rights.has_queenside(Side::Black));
    }

    #[test]
    fn remove_side_clears_both_rights_of_that_side() {
        let mut rights = CastlingRights::ALL;
        rights.remove_side(Side::Black);
        assert!(!rights.has_any(Side::Black));
        assert!(rights.has_kingside(Side::White));
        assert!(rights.has_queenside(Side::White));
    }

    #[test]
    fn each_right_is_its_own_bit() {
        let mut seen = 0u8;
        for side in [Side::White, Side::Black] {
            for castling_side in [CastlingSide::Kingside, CastlingSide::Queenside] {
                let mut rights = CastlingRights::new();
                rights.add(side, castling_side);
                assert_eq!(rights.as_u8().count_ones(), 1);
                assert_eq!(seen & rights.as_u8(), 0);
                seen |= rights.as_u8();
            }
        }
        assert_eq!(seen, CastlingRights::ALL.as_u8());
    }
}
