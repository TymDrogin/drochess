//! Attacks of sliding pieces (bishop, rook, queen), which depend on what
//! blocks their rays.

use crate::types::attacks::*;
use crate::types::*;

// Slider attacks are found by walking each ray until the first blocker (D14).
// This is slow but obviously correct; faster magic or PEXT lookups can come
// later and be tested against these functions.

/// Squares a rook on `square` attacks, given every occupied square. The first
/// blocker on each ray is included, whichever side it belongs to.
///
/// Each ray is walked one square at a time and stops after the first occupied
/// square. The callers remove own pieces from the result afterwards.
///
/// ```
/// use drochess::types::{sliders::rook_attacks, Bitboard, Square};
/// let a1 = Square::new_from_algebraic_notation("a1").unwrap();
/// let a3 = Square::new_from_algebraic_notation("a3").unwrap();
/// // A rook on a1 with a blocker on a3: a2, a3 up the file, b1 to h1 along the rank.
/// let attacks = rook_attacks(a1, a3.get_mask());
/// assert_eq!(attacks.count(), 2 + 7);
/// assert!(attacks.contains(a3));
/// ```
pub fn rook_attacks(square: Square, occupancy: Bitboard) -> Bitboard {
    let (file, rank) = square.get_file_rank();
    // only keep bits on this rook’s rays
    let blocker_mask = ROOK_MASKS[square.get_index()];
    let occ = occupancy & blocker_mask;

    let mut attack = Bitboard::EMPTY;

    // ─── NORTH (↑) ───
    for r in (rank + 1)..8 {
        let bb = Square::new_from_file_rank(file, r).get_mask();
        attack |= bb;
        if (bb & occ).is_not_empty() {
            break;
        }
    }

    // ─── SOUTH (↓) ───
    for r in (0..rank).rev() {
        let bb = Square::new_from_file_rank(file, r).get_mask();
        attack |= bb;
        if (bb & occ).is_not_empty() {
            break;
        }
    }

    // ─── EAST (→) ───
    for f in (file + 1)..8 {
        let bb = Square::new_from_file_rank(f, rank).get_mask();
        attack |= bb;
        if (bb & occ).is_not_empty() {
            break;
        }
    }

    // ─── WEST (←) ───
    for f in (0..file).rev() {
        let bb = Square::new_from_file_rank(f, rank).get_mask();
        attack |= bb;
        if (bb & occ).is_not_empty() {
            break;
        }
    }

    attack
}
/// Squares a bishop on `square` attacks; see [`rook_attacks`].
pub fn bishop_attacks(square: Square, occupancy: Bitboard) -> Bitboard {
    let idx = square.get_index();
    let (file, rank) = square.get_file_rank();

    // Only keep occupancy bits on the bishop’s diagonals
    let blocker_mask = BISHOP_MASKS[idx];
    let occ = occupancy & blocker_mask;

    let mut attack = Bitboard::EMPTY;

    // ─── NORTH‑EAST (↗) ───
    {
        let mut f = file + 1;
        let mut r = rank + 1;
        while f < 8 && r < 8 {
            let bb = Square::new_from_file_rank(f, r).get_mask();
            attack |= bb;
            if (bb & occ).is_not_empty() {
                break;
            }
            f += 1;
            r += 1;
        }
    }

    // ─── NORTH‑WEST (↖) ───
    {
        let mut f = file;
        let mut r = rank;
        while f > 0 && r < 7 {
            f -= 1;
            r += 1;
            let bb = Square::new_from_file_rank(f, r).get_mask();
            attack |= bb;
            if (bb & occ).is_not_empty() {
                break;
            }
        }
    }

    // ─── SOUTH‑EAST (↘) ───
    {
        let mut f = file;
        let mut r = rank;
        while f < 7 && r > 0 {
            f += 1;
            r -= 1;
            let bb = Square::new_from_file_rank(f, r).get_mask();
            attack |= bb;
            if (bb & occ).is_not_empty() {
                break;
            }
        }
    }

    // ─── SOUTH‑WEST (↙) ───
    {
        let mut f = file;
        let mut r = rank;
        while f > 0 && r > 0 {
            f -= 1;
            r -= 1;
            let bb = Square::new_from_file_rank(f, r).get_mask();
            attack |= bb;
            if (bb & occ).is_not_empty() {
                break;
            }
        }
    }

    attack
}

/// Squares a queen on `square` attacks: a rook's and a bishop's together.
pub fn queen_attacks(square: Square, occupancy: Bitboard) -> Bitboard {
    rook_attacks(square, occupancy) | bishop_attacks(square, occupancy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(name: &str) -> Square {
        Square::new_from_algebraic_notation(name).unwrap()
    }

    fn bb(names: &[&str]) -> Bitboard {
        names
            .iter()
            .fold(Bitboard::EMPTY, |acc, name| acc | sq(name).get_mask())
    }

    #[test]
    fn rook_on_empty_board_sees_its_file_and_rank() {
        let expected = bb(&[
            "d1", "d2", "d3", "d5", "d6", "d7", "d8", "a4", "b4", "c4", "e4", "f4", "g4", "h4",
        ]);
        assert_eq!(rook_attacks(sq("d4"), Bitboard::EMPTY), expected);
    }

    #[test]
    fn rook_in_corner_stops_at_blockers() {
        // Blockers on a3 and c1 are included; squares behind them are not.
        // The rook's own square in the occupancy changes nothing.
        let occupancy = bb(&["a1", "a3", "c1", "a5", "e1"]);
        assert_eq!(
            rook_attacks(sq("a1"), occupancy),
            bb(&["a2", "a3", "b1", "c1"])
        );
    }

    #[test]
    fn bishop_on_empty_board_sees_both_diagonals() {
        let expected = bb(&[
            "a1", "b2", "c3", "e5", "f6", "g7", "h8", "a7", "b6", "c5", "e3", "f2", "g1",
        ]);
        assert_eq!(bishop_attacks(sq("d4"), Bitboard::EMPTY), expected);
    }

    #[test]
    fn bishop_stops_at_a_blocker_on_every_diagonal() {
        let occupancy = bb(&["f6", "b6", "b2", "e3", "h8", "a7", "a1", "g1"]);
        assert_eq!(
            bishop_attacks(sq("d4"), occupancy),
            bb(&["e5", "f6", "c5", "b6", "c3", "b2", "e3"])
        );
    }

    #[test]
    fn bishop_in_corner_sees_one_diagonal() {
        assert_eq!(
            bishop_attacks(sq("h1"), bb(&["e4"])),
            bb(&["g2", "f3", "e4"])
        );
    }

    #[test]
    fn queen_is_rook_plus_bishop() {
        // Starting position: a queen on d1 is boxed in by its own pieces.
        let occupancy = Bitboard::new(0xFFFF_0000_0000_FFFF);
        assert_eq!(
            queen_attacks(sq("d1"), occupancy),
            bb(&["c1", "e1", "c2", "d2", "e2"])
        );
        // Middle of an empty board: 27 squares.
        assert_eq!(queen_attacks(sq("d4"), Bitboard::EMPTY).count(), 27);
    }

    #[test]
    fn bishop_stops_at_first_south_east_blocker() {
        // Bishop on c3, blocker on d2: going south-east it sees d2 but not e1.
        let attacks = bishop_attacks(sq("c3"), bb(&["d2"]));
        assert!(attacks.contains(sq("d2")));
        assert!(!attacks.contains(sq("e1")));
    }
}
