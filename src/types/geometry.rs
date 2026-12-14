//! Board geometry: sizes, file and rank masks, and directions.
//!
//! Squares use the LERF mapping (Little-Endian Rank-File): a1 = 0, b1 = 1,
//! ..., h1 = 7, a2 = 8, ..., h8 = 63. So the index of a square is
//! `rank * 8 + file`, and in a [`u64`] bitboard bit `i` stands for square `i`.
//! See <https://www.chessprogramming.org/Square_Mapping_Considerations>.
//!
//! ```text
//!   8 | 56 57 58 59 60 61 62 63
//!   7 | 48 49 50 51 52 53 54 55
//!   6 | 40 41 42 43 44 45 46 47
//!   5 | 32 33 34 35 36 37 38 39
//!   4 | 24 25 26 27 28 29 30 31
//!   3 | 16 17 18 19 20 21 22 23
//!   2 |  8  9 10 11 12 13 14 15
//!   1 |  0  1  2  3  4  5  6  7
//!     +------------------------
//!        a  b  c  d  e  f  g  h
//! ```
//!
//! With this mapping, moving one square in a direction is adding a fixed
//! number to the index (north `+8`, east `+1`, ...), so moving *every* piece
//! of a bitboard one step is a single bit shift (see [`shift`]).

/// Number of files (and of ranks) on the board.
pub const BOARD_SIDE_LENGTH: usize = 8;
/// Number of squares on the board.
pub const BOARD_NUM_OF_SQUARES: usize = BOARD_SIDE_LENGTH * BOARD_SIDE_LENGTH;
/// Number of sides (White and Black); the length of per-side arrays.
pub const SIDE_NUM: usize = 2;
/// Number of piece types (pawn to king); the length of per-piece arrays.
pub const PIECE_TYPES_NUM: usize = 6;

// File masks: every square of one file. Bit `i` is set for squares
// `file, file + 8, file + 16, ...`, which gives the repeating byte pattern.

/// All squares on the a-file.
pub const A_FILE: u64 = 0x0101010101010101;
/// All squares on the b-file.
pub const B_FILE: u64 = 0x0202020202020202;
/// All squares on the c-file.
pub const C_FILE: u64 = 0x0404040404040404;
/// All squares on the d-file.
pub const D_FILE: u64 = 0x0808080808080808;
/// All squares on the e-file.
pub const E_FILE: u64 = 0x1010101010101010;
/// All squares on the f-file.
pub const F_FILE: u64 = 0x2020202020202020;
/// All squares on the g-file.
pub const G_FILE: u64 = 0x4040404040404040;
/// All squares on the h-file.
pub const H_FILE: u64 = 0x8080808080808080;

// Rank masks: one full byte per rank, rank 1 in the lowest byte.

/// All squares on rank 1.
pub const RANK_1: u64 = 0x00000000000000FF;
/// All squares on rank 2.
pub const RANK_2: u64 = 0x000000000000FF00;
/// All squares on rank 3.
pub const RANK_3: u64 = 0x0000000000FF0000;
/// All squares on rank 4.
pub const RANK_4: u64 = 0x00000000FF000000;
/// All squares on rank 5.
pub const RANK_5: u64 = 0x000000FF00000000;
/// All squares on rank 6.
pub const RANK_6: u64 = 0x0000FF0000000000;
/// All squares on rank 7.
pub const RANK_7: u64 = 0x00FF000000000000;
/// All squares on rank 8.
pub const RANK_8: u64 = 0xFF00000000000000;

// Inverted file masks, to stop shifts from wrapping around the board edge.
//
// Shifting a bitboard east by one (`<< 1`) moves a piece on the h-file to the
// a-file of the next rank, which is not a chess move. Masking the result with
// `NOT_A_FILE` removes exactly those wrapped pieces. In general: after a shift
// that moves pieces east, mask out the files they could wrap onto on the west
// side, and the other way round.
// See <https://www.chessprogramming.org/General_Setwise_Operations#Shifting_Bitboards>.

/// Every square except the a-file. Masks out pieces that wrapped east off the h-file.
pub const NOT_A_FILE: u64 = !A_FILE;
/// Every square except the b-file.
pub const NOT_B_FILE: u64 = !B_FILE;
/// Every square except the c-file.
pub const NOT_C_FILE: u64 = !C_FILE;
/// Every square except the d-file.
pub const NOT_D_FILE: u64 = !D_FILE;
/// Every square except the e-file.
pub const NOT_E_FILE: u64 = !E_FILE;
/// Every square except the f-file.
pub const NOT_F_FILE: u64 = !F_FILE;
/// Every square except the g-file.
pub const NOT_G_FILE: u64 = !G_FILE;
/// Every square except the h-file. Masks out pieces that wrapped west off the a-file.
pub const NOT_H_FILE: u64 = !H_FILE;

/// Every square except the a- and b-files. A knight jumping two files east
/// can wrap onto either of them.
pub const NOT_AB_FILE: u64 = NOT_A_FILE & NOT_B_FILE;
/// Every square except the g- and h-files. A knight jumping two files west
/// can wrap onto either of them.
pub const NOT_GH_FILE: u64 = NOT_G_FILE & NOT_H_FILE;

// Knight directions: the change of square index for each of the eight
// knight jumps, named by compass points (`NO_NO_EA` = two north, one east).
// See <https://www.chessprogramming.org/Knight_Pattern>.

/// Knight jump two north, one east (+17).
pub const NO_NO_EA: i32 = 17;
/// Knight jump one north, two east (+10).
pub const NO_EA_EA: i32 = 10;
/// Knight jump one south, two east (-6).
pub const SO_EA_EA: i32 = -6;
/// Knight jump two south, one east (-15).
pub const SO_SO_EA: i32 = -15;
/// Knight jump two south, one west (-17).
pub const SO_SO_WE: i32 = -17;
/// Knight jump one south, two west (-10).
pub const SO_WE_WE: i32 = -10;
/// Knight jump one north, two west (+6).
pub const NO_WE_WE: i32 = 6;
/// Knight jump two north, one west (+15).
pub const NO_NO_WE: i32 = 15;

// The eight one-step directions, used by kings, pawns and sliding pieces.
// North is towards rank 8 (White's forward direction).

/// One step north, towards rank 8 (+8).
pub const NORTH: i32 = 8;
/// One step north-east (+9).
pub const NORTHEAST: i32 = 9;
/// One step east, towards the h-file (+1).
pub const EAST: i32 = 1;
/// One step south-east (-7).
pub const SOUTHEAST: i32 = -7;
/// One step south, towards rank 1 (-8).
pub const SOUTH: i32 = -8;
/// One step south-west (-9).
pub const SOUTHWEST: i32 = -9;
/// One step west, towards the a-file (-1).
pub const WEST: i32 = -1;
/// One step north-west (+7).
pub const NORTHWEST: i32 = 7;

/// Shifts a bitboard by `dir` squares: up for a positive direction, down for
/// a negative one. Bits shifted off the board are lost.
///
/// This moves every piece of the bitboard at once. Pieces on the a- or h-file
/// can wrap to the other side of the board, so callers mask the result with
/// one of the `NOT_*_FILE` masks.
///
/// ```
/// use drochess::types::geometry::{shift, NORTH, RANK_2, RANK_3};
/// // All of White's pawns on rank 2 step forward one square.
/// assert_eq!(shift(RANK_2, NORTH), RANK_3);
/// ```
pub const fn shift(bitboard: u64, dir: i32) -> u64 {
    if dir >= 0 {
        bitboard << dir
    } else {
        bitboard >> -dir
    }
}
