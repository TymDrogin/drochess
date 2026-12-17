//! The pieces on the board, as bitboards.
//!
//! Removing a piece uses XOR (`pieces ^= mask`) rather than AND-NOT
//! (`pieces &= !mask`). Both clear a bit that is set, but XOR would *set* a
//! bit that is clear, so the piece must really be there. In exchange XOR is
//! one instruction instead of two, and the same XOR undoes itself.

use crate::types::geometry::*;
use crate::types::{Bitboard, PieceType, Side, Square};

/// Every piece on the board: one bitboard per piece type and colour, plus
/// one per colour with all of that colour's pieces.
///
/// The per-colour bitboards are redundant (they are the OR of six piece
/// bitboards) but are kept up to date on every change, because move
/// generation asks "which squares hold my pieces?" all the time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Board {
    /// Indexed by [`Board::piece_index`]: 0 to 5 are White's pawn to king,
    /// 6 to 11 are Black's.
    pub pieces: [Bitboard; PIECE_TYPES_NUM * 2],
    /// All of one side's pieces, indexed by side (0 = White, 1 = Black).
    pub occupancy: [Bitboard; 2],
}
impl Default for Board {
    fn default() -> Self {
        Self {
            pieces: [Bitboard::EMPTY; PIECE_TYPES_NUM * 2],
            occupancy: [Bitboard::EMPTY; 2],
        }
    }
}
impl Board {
    /// The squares holding pieces of this type and colour.
    #[inline(always)]
    pub fn get_bitboard_of(&self, pt: PieceType, side: Side) -> Bitboard {
        self.pieces[Self::piece_index(pt, side)]
    }
    /// The same squares as [`Board::get_bitboard_of`], as a list.
    #[inline(always)]
    pub fn get_squares_of(&self, pt: PieceType, side: Side) -> Vec<Square> {
        self.get_bitboard_of(pt, side).collect()
    }
    /// The piece on `square`, or `None` if it is empty. Checks the twelve
    /// bitboards in turn, so it is slower than a bitboard test; it is used
    /// when a move is made and for display, not in move generation.
    pub fn get_piece_at_square(&self, square: Square) -> Option<(PieceType, Side)> {
        self.pieces
            .iter()
            .enumerate()
            .find(|&(_, &bitboard)| bitboard.contains(square))
            .map(|(i, _)| {
                let pt = PieceType::from_u8((i % PIECE_TYPES_NUM) as u8);
                let side = if i < PIECE_TYPES_NUM {
                    Side::White
                } else {
                    Side::Black
                };
                (pt, side)
            })
    }
    /// The type of `side`'s piece on `square`, or `None` if `side` has none
    /// there. Checks only `side`'s six bitboards, so it is twice as fast as
    /// [`Board::get_piece_at_square`] when the side is known.
    #[inline]
    pub fn piece_type_at(&self, square: Square, side: Side) -> Option<PieceType> {
        let start = side as usize * PIECE_TYPES_NUM;
        (0..PIECE_TYPES_NUM)
            .find(|&i| self.pieces[start + i].contains(square))
            .map(|i| PieceType::from_u8(i as u8))
    }
    /// Puts a piece on `square`, which must be empty.
    #[inline(always)]
    pub fn add_piece(&mut self, square: Square, pt: PieceType, side: Side) {
        let piece_mask = square.get_mask();
        self.pieces[Self::piece_index(pt, side)] |= piece_mask;

        self.occupancy[side as usize] |= piece_mask;
    }
    /// Removes a piece that must be on `square` (see the module notes on XOR).
    #[inline]
    pub fn remove_piece(&mut self, square: Square, pt: PieceType, side: Side) {
        let piece_mask = square.get_mask();

        self.pieces[Self::piece_index(pt, side)] ^= piece_mask;

        self.occupancy[side as usize] ^= piece_mask;
    }
    /// Moves a piece from `from_square` to `to_square`. The piece must be on
    /// `from_square` and `to_square` must be empty: remove a captured piece
    /// first.
    pub fn move_piece(
        &mut self,
        from_square: Square,
        to_square: Square,
        pt: PieceType,
        side: Side,
    ) {
        let from_mask = from_square.get_mask();
        let to_mask = to_square.get_mask();

        // Remove piece from the old square
        self.pieces[Self::piece_index(pt, side)] ^= from_mask;
        self.occupancy[side as usize] ^= from_mask;

        // Place piece on the new square
        self.pieces[Self::piece_index(pt, side)] |= to_mask;
        self.occupancy[side as usize] |= to_mask;
    }

    /// True when any piece, of either colour, stands on `square`.
    #[inline(always)]
    pub fn is_square_occupied(&self, square: Square) -> bool {
        (self.occupancy[0] | self.occupancy[1]).contains(square)
    }
    /// The index into [`Board::pieces`] for a piece type and colour:
    /// the piece type's number, plus 6 for Black.
    #[inline(always)]
    pub fn piece_index(pt: PieceType, side: Side) -> usize {
        pt as usize + (side as usize * PIECE_TYPES_NUM)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_place_piece_and_get_bitboard() {
        let mut board = Board::default();
        let sq = Square::new_from_algebraic_notation("e4").unwrap();

        board.add_piece(sq, PieceType::Pawn, Side::White);

        let bitboard = board.get_bitboard_of(PieceType::Pawn, Side::White);
        assert_eq!(bitboard, sq.get_mask());

        assert_eq!(board.occupancy[Side::White as usize], sq.get_mask());
        assert!(board.is_square_occupied(sq));
    }

    #[test]
    fn test_get_squares_of() {
        let mut board = Board::default();
        let sq1 = Square::new_from_algebraic_notation("a2").unwrap();
        let sq2 = Square::new_from_algebraic_notation("b2").unwrap();

        board.add_piece(sq1, PieceType::Pawn, Side::White);
        board.add_piece(sq2, PieceType::Pawn, Side::White);

        let squares = board.get_squares_of(PieceType::Pawn, Side::White);
        let indices: Vec<usize> = squares.iter().map(|s| s.get_index()).collect();

        assert!(indices.contains(&sq1.get_index()));
        assert!(indices.contains(&sq2.get_index()));
        assert_eq!(indices.len(), 2);
    }

    #[test]
    fn test_piece_type_at() {
        let mut board = Board::default();
        let sq = Square::new_from_algebraic_notation("d5").unwrap();

        assert_eq!(board.piece_type_at(sq, Side::White), None);
        assert_eq!(board.piece_type_at(sq, Side::Black), None);

        board.add_piece(sq, PieceType::Knight, Side::Black);

        assert_eq!(
            board.piece_type_at(sq, Side::Black),
            Some(PieceType::Knight)
        );
        assert_eq!(board.piece_type_at(sq, Side::White), None);
    }

    #[test]
    fn test_get_piece_at_square() {
        let mut board = Board::default();
        let sq = Square::new_from_algebraic_notation("d5").unwrap();

        assert_eq!(board.get_piece_at_square(sq), None);

        board.add_piece(sq, PieceType::Knight, Side::Black);

        let piece = board.get_piece_at_square(sq);
        assert!(piece.is_some());

        let (pt, side) = piece.unwrap();
        assert_eq!(pt, PieceType::Knight);
        assert_eq!(side, Side::Black);
    }

    #[test]
    fn test_is_square_occupied() {
        let mut board = Board::default();
        let sq_empty = Square::new_from_algebraic_notation("a1").unwrap();
        let sq_occupied = Square::new_from_algebraic_notation("h8").unwrap();

        assert!(!board.is_square_occupied(sq_empty));

        board.add_piece(sq_occupied, PieceType::King, Side::White);
        assert!(board.is_square_occupied(sq_occupied));
    }

    #[test]
    fn test_piece_index_consistency() {
        for side in &[Side::White, Side::Black] {
            for pt_u8 in 0..PIECE_TYPES_NUM {
                let pt = PieceType::from_u8(pt_u8 as u8);
                let index = Board::piece_index(pt, *side);

                if *side == Side::White {
                    assert!(index < PIECE_TYPES_NUM);
                } else {
                    assert!(index >= PIECE_TYPES_NUM);
                }
            }
        }
    }
    #[test]
    fn test_move_piece() {
        let mut board = Board::default();
        let from = Square::new_from_algebraic_notation("e2").unwrap();
        let to = Square::new_from_algebraic_notation("e4").unwrap();

        // Place a white pawn on e2
        board.add_piece(from, PieceType::Pawn, Side::White);
        assert!(board.is_square_occupied(from));
        assert!(!board.is_square_occupied(to));

        // Move it from e2 to e4
        board.move_piece(from, to, PieceType::Pawn, Side::White);

        // After the move:
        // - e2 should be empty
        assert!(!board.is_square_occupied(from));
        assert_eq!(board.get_piece_at_square(from), None);

        // - e4 should have the pawn
        assert!(board.is_square_occupied(to));
        let piece_on_to = board.get_piece_at_square(to).unwrap();
        assert_eq!(piece_on_to, (PieceType::Pawn, Side::White));

        // - bitboards must reflect the move:
        let pawn_bb = board.get_bitboard_of(PieceType::Pawn, Side::White);
        assert_eq!(pawn_bb, to.get_mask());

        // - occupancy for White should match the pawn mask on e4
        assert_eq!(board.occupancy[Side::White as usize], to.get_mask());
    }
}
