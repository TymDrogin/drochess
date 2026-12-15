//! The pieces on the board, as bitboards and as a square-indexed array.
//!
//! The bitboards answer "where are all the white knights?"; the array answers
//! "which piece is on e4?" with one lookup. Every change goes through
//! [`Board::add_piece`], [`Board::remove_piece`] or [`Board::move_piece`],
//! which update both, so they cannot disagree.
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
///
/// The `squares` array is a second copy of the same information, one byte per
/// square: the [`Board::piece_index`] of the piece standing there, or
/// `EMPTY_SQUARE` for none. It makes [`Board::get_piece_at_square`] a single
/// lookup, and costs 64 bytes in every copy of the board.
///
/// Change the fields only through the methods below. Writing to `pieces` or
/// `occupancy` directly leaves the array out of step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Board {
    /// Indexed by [`Board::piece_index`]: 0 to 5 are White's pawn to king,
    /// 6 to 11 are Black's.
    pub pieces: [Bitboard; PIECE_TYPES_NUM * 2],
    /// All of one side's pieces, indexed by side (0 = White, 1 = Black).
    pub occupancy: [Bitboard; 2],
    /// What stands on each square (indexed by square number, a1 = 0): a
    /// [`Board::piece_index`] from 0 to 11, or `EMPTY_SQUARE`.
    squares: [u8; 64],
}

/// The value in the square array for a square with no piece on it.
const EMPTY_SQUARE: u8 = u8::MAX;

/// The piece for each [`Board::piece_index`], for decoding the square array.
const PIECE_OF_INDEX: [(PieceType, Side); PIECE_TYPES_NUM * 2] = [
    (PieceType::Pawn, Side::White),
    (PieceType::Knight, Side::White),
    (PieceType::Bishop, Side::White),
    (PieceType::Rook, Side::White),
    (PieceType::Queen, Side::White),
    (PieceType::King, Side::White),
    (PieceType::Pawn, Side::Black),
    (PieceType::Knight, Side::Black),
    (PieceType::Bishop, Side::Black),
    (PieceType::Rook, Side::Black),
    (PieceType::Queen, Side::Black),
    (PieceType::King, Side::Black),
];
impl Default for Board {
    fn default() -> Self {
        Self {
            pieces: [Bitboard::EMPTY; PIECE_TYPES_NUM * 2],
            occupancy: [Bitboard::EMPTY; 2],
            squares: [EMPTY_SQUARE; 64],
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
        let bitboard = self.get_bitboard_of(pt, side);
        Square::from_bitboard(bitboard)
    }
    /// The piece on `square`, or `None` if it is empty: one lookup in the
    /// square array.
    #[inline(always)]
    pub fn get_piece_at_square(&self, square: Square) -> Option<(PieceType, Side)> {
        match self.squares[square.get_index()] {
            EMPTY_SQUARE => None,
            i => Some(PIECE_OF_INDEX[i as usize]),
        }
    }
    /// Puts a piece on `square`, which must be empty.
    #[inline(always)]
    pub fn add_piece(&mut self, square: Square, pt: PieceType, side: Side) {
        let piece_mask = square.get_mask();
        self.pieces[Self::piece_index(pt, side)] |= piece_mask;

        self.occupancy[side as usize] |= piece_mask;
        self.squares[square.get_index()] = Self::piece_index(pt, side) as u8;
    }
    /// Removes a piece that must be on `square` (see the module notes on XOR).
    #[inline]
    pub fn remove_piece(&mut self, square: Square, pt: PieceType, side: Side) {
        let piece_mask = square.get_mask();

        self.pieces[Self::piece_index(pt, side)] ^= piece_mask;

        self.occupancy[side as usize] ^= piece_mask;
        self.squares[square.get_index()] = EMPTY_SQUARE;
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

        self.squares[from_square.get_index()] = EMPTY_SQUARE;
        self.squares[to_square.get_index()] = Self::piece_index(pt, side) as u8;
    }

    /// Checks that the square array and the bitboards describe the same
    /// pieces. Used by `make_move` in debug builds and by tests.
    pub fn assert_consistent(&self) {
        for i in 0..64u8 {
            let sq = Square::new(i);
            let from_bitboards = self
                .pieces
                .iter()
                .position(|bb| bb.contains(sq))
                .map(|i| i as u8)
                .unwrap_or(EMPTY_SQUARE);
            assert_eq!(
                self.squares[i as usize], from_bitboards,
                "square array and bitboards disagree on square {i}"
            );
        }
        for side in 0..2 {
            let all = self.pieces[side * PIECE_TYPES_NUM..(side + 1) * PIECE_TYPES_NUM]
                .iter()
                .fold(Bitboard::EMPTY, |acc, &bb| acc | bb);
            assert_eq!(self.occupancy[side], all, "occupancy of side {side} is off");
        }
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
    fn array_follows_add_remove_and_move() {
        let mut board = Board::default();
        board.assert_consistent();
        let a = Square::new_from_algebraic_notation("a1").unwrap();
        let b = Square::new_from_algebraic_notation("h8").unwrap();
        board.add_piece(a, PieceType::Rook, Side::Black);
        board.assert_consistent();
        board.move_piece(a, b, PieceType::Rook, Side::Black);
        board.assert_consistent();
        assert_eq!(board.get_piece_at_square(a), None);
        assert_eq!(
            board.get_piece_at_square(b),
            Some((PieceType::Rook, Side::Black))
        );
        board.remove_piece(b, PieceType::Rook, Side::Black);
        board.assert_consistent();
        assert_eq!(board, Board::default());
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
