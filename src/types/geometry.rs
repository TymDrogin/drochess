//! Board geometry: sizes, file and rank masks, and directions.
//!
//! Squares use the LERF mapping (a1 = 0, b1 = 1, ..., h8 = 63):
//! https://www.chessprogramming.org/Square_Mapping_Considerations

pub const BOARD_SIDE_LENGTH: usize = 8;
pub const BOARD_NUM_OF_SQUARES: usize = BOARD_SIDE_LENGTH * BOARD_SIDE_LENGTH;
pub const SIDE_NUM: usize = 2;
pub const PIECE_TYPES_NUM: usize = 6;

// File bitboards
pub const A_FILE: u64 = 0x0101010101010101;
pub const B_FILE: u64 = 0x0202020202020202;
pub const C_FILE: u64 = 0x0404040404040404;
pub const D_FILE: u64 = 0x0808080808080808;
pub const E_FILE: u64 = 0x1010101010101010;
pub const F_FILE: u64 = 0x2020202020202020;
pub const G_FILE: u64 = 0x4040404040404040;
pub const H_FILE: u64 = 0x8080808080808080;

pub const RANK_1: u64 = 0x00000000000000FF;
pub const RANK_2: u64 = 0x000000000000FF00;
pub const RANK_3: u64 = 0x0000000000FF0000;
pub const RANK_4: u64 = 0x00000000FF000000;
pub const RANK_5: u64 = 0x000000FF00000000;
pub const RANK_6: u64 = 0x0000FF0000000000;
pub const RANK_7: u64 = 0x00FF000000000000;
pub const RANK_8: u64 = 0xFF00000000000000;

// Inverted file bitmasks (to prevent wrapping)
pub const NOT_A_FILE: u64 = !A_FILE;
pub const NOT_B_FILE: u64 = !B_FILE;
pub const NOT_C_FILE: u64 = !C_FILE;
pub const NOT_D_FILE: u64 = !D_FILE;
pub const NOT_E_FILE: u64 = !E_FILE;
pub const NOT_F_FILE: u64 = !F_FILE;
pub const NOT_G_FILE: u64 = !G_FILE;
pub const NOT_H_FILE: u64 = !H_FILE;

// Combined file bitmasks to prevent wrapping)
pub const NOT_AB_FILE: u64 = NOT_A_FILE & NOT_B_FILE;
pub const NOT_GH_FILE: u64 = NOT_G_FILE & NOT_H_FILE;

// Check out https://www.chessprogramming.org/Knight_Pattern for idea what they are for
pub const NO_NO_EA: i32 = 17; // North-North-East
pub const NO_EA_EA: i32 = 10; // North-East-East
pub const SO_EA_EA: i32 = -6; // South-East-East
pub const SO_SO_EA: i32 = -15; // South-South-East
pub const SO_SO_WE: i32 = -17; // South-South-West
pub const SO_WE_WE: i32 = -10; // South-West-West
pub const NO_WE_WE: i32 = 6; // North-West-West
pub const NO_NO_WE: i32 = 15; // North-North-West
                              // King and pawn offsets for attacks
pub const NORTH: i32 = 8; // North
pub const NORTHEAST: i32 = 9; // Northeast
pub const EAST: i32 = 1; // East
pub const SOUTHEAST: i32 = -7; // Southeast
pub const SOUTH: i32 = -8; // South
pub const SOUTHWEST: i32 = -9; // Southwest
pub const WEST: i32 = -1; // West
pub const NORTHWEST: i32 = 7; // Northwest

/// Shifts a bitboard by `dir` squares: up for a positive direction, down for
/// a negative one. Bits shifted off the board are lost.
pub const fn shift(bitboard: u64, dir: i32) -> u64 {
    if dir >= 0 {
        bitboard << dir
    } else {
        bitboard >> -dir
    }
}
