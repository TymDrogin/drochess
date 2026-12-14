//! Zobrist hashing: a 64-bit key for a position, made by XOR-ing one random
//! key per feature (each piece on its square, the castling rights, the en
//! passant file and Black to move).
//!
//! All keys come from one xorshift stream, computed at compile time, as in
//! Stockfish. One stream means no two keys repeat, and the keys never change
//! between builds.

use crate::position::constants::CASTLING_CONFIGURATIONS_NUM;
use crate::position::Position;
use crate::types::geometry::*;
use crate::types::*;

const PIECE_KINDS: usize = PIECE_TYPES_NUM * 2;

/// Every Zobrist key the hash uses.
pub struct ZobristKeys {
    /// Indexed by piece (0..6 White, 6..12 Black) and then square.
    pub pieces: [[u64; BOARD_NUM_OF_SQUARES]; PIECE_KINDS],
    /// Indexed by the castling rights bits (`CastlingRights::as_u8`).
    pub castling: [u64; CASTLING_CONFIGURATIONS_NUM],
    /// Indexed by the file of the en passant square.
    pub en_passant: [u64; BOARD_SIDE_LENGTH],
    /// XOR-ed in when Black is to move.
    pub black_to_move: u64,
}

const SEED: u64 = 1070372;

/// The xorshift64* step Stockfish uses. Returns the new state and a key.
const fn next(state: u64) -> (u64, u64) {
    let mut s = state;
    s ^= s >> 12;
    s ^= s << 25;
    s ^= s >> 27;
    (s, s.wrapping_mul(2685821657736338717))
}

const fn generate_keys() -> ZobristKeys {
    let mut keys = ZobristKeys {
        pieces: [[0; BOARD_NUM_OF_SQUARES]; PIECE_KINDS],
        castling: [0; CASTLING_CONFIGURATIONS_NUM],
        en_passant: [0; BOARD_SIDE_LENGTH],
        black_to_move: 0,
    };
    let mut state = SEED;
    let mut key;

    let mut piece = 0;
    while piece < PIECE_KINDS {
        let mut square = 0;
        while square < BOARD_NUM_OF_SQUARES {
            (state, key) = next(state);
            keys.pieces[piece][square] = key;
            square += 1;
        }
        piece += 1;
    }
    let mut file = 0;
    while file < BOARD_SIDE_LENGTH {
        (state, key) = next(state);
        keys.en_passant[file] = key;
        file += 1;
    }
    let mut rights = 0;
    while rights < CASTLING_CONFIGURATIONS_NUM {
        (state, key) = next(state);
        keys.castling[rights] = key;
        rights += 1;
    }
    (_, key) = next(state);
    keys.black_to_move = key;

    keys
}

/// The keys, generated once at compile time by `generate_keys`.
pub static KEYS: ZobristKeys = generate_keys();

/// Computes Zobrist hashes.
///
/// The hash of a position is the XOR of the keys of everything in it. XOR
/// undoes itself, so when a move changes one feature, the hash is updated by
/// XOR-ing that feature's old key out and its new key in, a few operations
/// instead of a full recompute: `make_move` does exactly that. [`Zobrist::hash`]
/// computes it from scratch, for FEN reading and to check the updates in tests.
/// See <https://www.chessprogramming.org/Zobrist_Hashing>.
pub struct Zobrist;
impl Zobrist {
    /// Computes the hash of a position from scratch.
    pub fn hash(game: &Position) -> u64 {
        let mut hash: u64 = 0;

        for i in 0..PIECE_TYPES_NUM {
            let piece_type = PieceType::from_u8(i as u8);
            for sq in game.board.get_bitboard_of(piece_type, Side::White) {
                hash ^= KEYS.pieces[i][sq.get_index()];
            }
            for sq in game.board.get_bitboard_of(piece_type, Side::Black) {
                hash ^= KEYS.pieces[i + PIECE_TYPES_NUM][sq.get_index()];
            }
        }

        hash ^= KEYS.castling[game.castling_rights.as_u8() as usize];

        if let Some(ep) = game.en_passant {
            hash ^= KEYS.en_passant[ep.get_file() as usize];
        }

        if game.side_to_move == Side::Black {
            hash ^= KEYS.black_to_move;
        }

        hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn all_keys() -> Vec<u64> {
        let mut keys: Vec<u64> = KEYS.pieces.iter().flatten().copied().collect();
        keys.extend(KEYS.castling.iter());
        keys.extend(KEYS.en_passant.iter());
        keys.push(KEYS.black_to_move);
        keys
    }

    #[test]
    fn keys_are_distinct_and_nonzero() {
        let keys = all_keys();
        assert_eq!(keys.len(), 12 * 64 + 16 + 8 + 1);
        assert!(keys.iter().all(|k| *k != 0), "a key is zero");
        let unique: HashSet<u64> = keys.iter().copied().collect();
        assert_eq!(unique.len(), keys.len(), "two keys are equal");
    }
}
