use crate::gamestate::constants::*;
use crate::types::{Bitboard, PieceType, Side, Square};

// Safe mode of removing something:  pieces =& !mask_of_a_thing to remove
// Unsafe mode of removing something: pieces ^= mask_of_a_thing to remove
// First one works, second one is faster, but can lead to bugs if you use it incorrectly, for example if the piece is not ther already

#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    pub pieces: [Bitboard; PIECE_TYPES_NUM * 2], // 0-5 are white pieces, 6-11 are black pieces
    pub occupancy: [Bitboard; 2],                // 0 is white occupancy, 1 is black occupancy
}
impl Default for Board {
    fn default() -> Self {
        Self {
            pieces: [0; PIECE_TYPES_NUM * 2],
            occupancy: [0; 2],
        }
    }
}
impl Board {
    #[inline(always)]
    pub fn get_bitboard_of(&self, pt: PieceType, side: Side) -> Bitboard {
        self.pieces[Self::piece_index(pt, side)]
    }
    #[inline(always)]
    pub fn get_squares_of(&self, pt: PieceType, side: Side) -> Vec<Square> {
        let bitboard = self.get_bitboard_of(pt, side);
        Square::from_bitboard(bitboard)
    }
    pub fn get_piece_at_square(&self, square: Square) -> Option<(PieceType, Side)> {
        let piece_mask = square.get_mask();

        self.pieces
            .iter()
            .enumerate()
            .find(|&(_, &bitboard)| bitboard & piece_mask != 0)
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
    #[inline(always)]
    pub fn add_piece(&mut self, square: Square, pt: PieceType, side: Side) {
        let piece_mask = square.get_mask();
        self.pieces[Self::piece_index(pt, side)] |= piece_mask;

        self.occupancy[side as usize] |= piece_mask;
    }
    #[inline]
    fn remove_piece(&mut self, square: Square, pt: PieceType, side: Side) {
        let piece_mask = square.get_mask();

        self.pieces[Self::piece_index(pt, side)] ^= piece_mask;

        self.occupancy[side as usize] ^= piece_mask;
    }
    // Cannot be used before calling the capture_piece function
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

    #[inline(always)]
    pub fn is_square_occupied(&self, square: Square) -> bool {
        let piece_mask = square.get_mask();
        ((self.occupancy[0] | self.occupancy[1]) & piece_mask) != 0
    }
    #[inline(always)]
    pub fn piece_index(pt: PieceType, side: Side) -> usize {
        pt as usize + (side as usize * PIECE_TYPES_NUM)
    }
}
