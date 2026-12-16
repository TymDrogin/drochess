//! Attacks of sliding pieces (bishop, rook, queen), which depend on what
//! blocks their rays.
//!
//! [`rook_attacks`], [`bishop_attacks`] and [`queen_attacks`] use **magic
//! bitboards** (roadmap M9.1). Only the pieces on a slider's blocker mask
//! ([`ROOK_MASKS`], [`BISHOP_MASKS`]) matter, and there are at most 4,096
//! such blocker sets per rook square (512 per bishop square). Multiplying
//! the masked occupancy by a well-chosen "magic" number and keeping the top
//! 12 (or 9) bits turns each blocker set into a small index, without
//! collisions that would give a wrong answer; the attacks for that index are
//! precomputed in a table. A lookup is then a mask, a multiply, a shift and
//! one memory read. See <https://www.chessprogramming.org/Magic_Bitboards>.
//!
//! The magic numbers are published constants (see the private `magics`
//! module for their source). The table, about 707 KB, is filled once when the
//! engine starts ([`init`], or on first use), from the ray-walking functions
//! [`rook_attacks_by_rays`] and [`bishop_attacks_by_rays`] (D14). Those stay
//! as the reference: a test checks every blocker set of every square against
//! them.
//!
//! With the opt-in `pext` Cargo feature (roadmap M9.2), the public functions
//! use the BMI2 `pext` instruction instead (the private `pext` module): the
//! masked occupancy's bits, packed together, index the table directly. That
//! needs a CPU with BMI2 and a build that enables it; the default build, and
//! the official one, use magic bitboards on any x86-64 CPU with POPCNT (D14,
//! D33). The magic lookup stays compiled either way, so the tests check both.

use std::sync::LazyLock;

use crate::types::attacks::*;
use crate::types::geometry::BOARD_NUM_OF_SQUARES;
use crate::types::magics::*;
#[cfg(feature = "pext")]
use crate::types::pext;
use crate::types::*;

// With the `pext` feature, the magic table and lookups are used only by the
// tests, which keep checking them; hence the `allow(dead_code)`s.

/// The shared attack table for rooks and bishops, indexed by
/// `offset + (masked occupancy × magic) >> shift`. Built on first use.
#[cfg_attr(feature = "pext", allow(dead_code))]
static ATTACK_TABLE: LazyLock<Box<[Bitboard]>> = LazyLock::new(build_attack_table);

// Every index the lookups can compute is below TABLE_LEN, checked here at
// compile time: a rook index is at most `offset + 2^12 - 1`, a bishop index
// `offset + 2^9 - 1`, and `table_len` takes the maximum of those ends.
const _: () = {
    let mut sq = 0;
    while sq < BOARD_NUM_OF_SQUARES {
        assert!(ROOK_MAGICS[sq].offset + (1 << ROOK_BITS) <= TABLE_LEN);
        assert!(BISHOP_MAGICS[sq].offset + (1 << BISHOP_BITS) <= TABLE_LEN);
        sq += 1;
    }
};

/// Fills the slider attack table now instead of on first use, so the time it
/// takes (a few milliseconds) isn't counted in the first search. Calling it
/// again does nothing.
///
/// In a build with the `pext` feature it fills the PEXT table instead, after
/// checking that the CPU has BMI2: on one without, it prints why and exits
/// the process.
pub fn init() {
    #[cfg(feature = "pext")]
    {
        pext::check_cpu();
        pext::init();
    }
    #[cfg(not(feature = "pext"))]
    LazyLock::force(&ATTACK_TABLE);
}

#[cfg_attr(feature = "pext", allow(dead_code))]
fn build_attack_table() -> Box<[Bitboard]> {
    // No slider ever attacks nothing, so EMPTY marks an unused entry.
    let mut table = vec![Bitboard::EMPTY; TABLE_LEN].into_boxed_slice();
    for index in 0..BOARD_NUM_OF_SQUARES {
        let square = Square::new(index as u8);
        fill_slice(
            &mut table,
            square,
            ROOK_MASKS[index],
            ROOK_MAGICS[index],
            ROOK_BITS,
            rook_attacks_by_rays,
        );
        fill_slice(
            &mut table,
            square,
            BISHOP_MASKS[index],
            BISHOP_MAGICS[index],
            BISHOP_BITS,
            bishop_attacks_by_rays,
        );
    }
    table
}

/// Writes the attacks for every subset of `mask` into `square`'s slice.
#[cfg_attr(feature = "pext", allow(dead_code))]
fn fill_slice(
    table: &mut [Bitboard],
    square: Square,
    mask: Bitboard,
    magic: Magic,
    bits: u32,
    by_rays: fn(Square, Bitboard) -> Bitboard,
) {
    // Walk all subsets of the mask ("Carry-Rippler"), starting and ending at 0.
    let mask = mask.as_u64();
    let mut subset = 0u64;
    loop {
        let attacks = by_rays(square, Bitboard::new(subset));
        let index = magic_index(subset, magic, bits);
        // Slices overlap only where they agree; anything else is a bad magic.
        assert!(
            table[index].is_empty() || table[index] == attacks,
            "magic collision on square {}",
            square.get_index()
        );
        table[index] = attacks;
        subset = subset.wrapping_sub(mask) & mask;
        if subset == 0 {
            break;
        }
    }
}

#[inline(always)]
#[cfg_attr(feature = "pext", allow(dead_code))]
const fn magic_index(masked_occupancy: u64, magic: Magic, bits: u32) -> usize {
    (masked_occupancy.wrapping_mul(magic.factor) >> (64 - bits)) as usize + magic.offset
}

/// Squares a rook on `square` attacks, given every occupied square. The first
/// blocker on each ray is included, whichever side it belongs to; the callers
/// remove own pieces from the result afterwards.
///
/// A magic-bitboard lookup (a PEXT lookup with the `pext` feature);
/// [`rook_attacks_by_rays`] gives the same answer the slow way.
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
#[inline]
pub fn rook_attacks(square: Square, occupancy: Bitboard) -> Bitboard {
    #[cfg(feature = "pext")]
    return pext::rook_attacks(square, occupancy);
    #[cfg(not(feature = "pext"))]
    rook_attacks_magic(square, occupancy)
}

/// Squares a bishop on `square` attacks; see [`rook_attacks`]. A
/// magic-bitboard lookup (PEXT with the `pext` feature), the same as
/// [`bishop_attacks_by_rays`].
#[inline]
pub fn bishop_attacks(square: Square, occupancy: Bitboard) -> Bitboard {
    #[cfg(feature = "pext")]
    return pext::bishop_attacks(square, occupancy);
    #[cfg(not(feature = "pext"))]
    bishop_attacks_magic(square, occupancy)
}

/// [`rook_attacks`] by magic bitboards.
#[inline(always)]
#[cfg_attr(feature = "pext", allow(dead_code))]
fn rook_attacks_magic(square: Square, occupancy: Bitboard) -> Bitboard {
    let sq = square.get_index();
    let index = magic_index(
        (occupancy & ROOK_MASKS[sq]).as_u64(),
        ROOK_MAGICS[sq],
        ROOK_BITS,
    );
    // SAFETY: `index` is `offset + (x >> 52)` with `x >> 52 < 2^12`, so it is
    // below `ROOK_MAGICS[sq].offset + 2^12`, which the compile-time check
    // above proves is at most TABLE_LEN, the table's length.
    unsafe { *ATTACK_TABLE.get_unchecked(index) }
}

/// [`bishop_attacks`] by magic bitboards.
#[inline(always)]
#[cfg_attr(feature = "pext", allow(dead_code))]
fn bishop_attacks_magic(square: Square, occupancy: Bitboard) -> Bitboard {
    let sq = square.get_index();
    let index = magic_index(
        (occupancy & BISHOP_MASKS[sq]).as_u64(),
        BISHOP_MAGICS[sq],
        BISHOP_BITS,
    );
    // SAFETY: `index` is `offset + (x >> 55)` with `x >> 55 < 2^9`, so it is
    // below `BISHOP_MAGICS[sq].offset + 2^9`, which the compile-time check
    // above proves is at most TABLE_LEN, the table's length.
    unsafe { *ATTACK_TABLE.get_unchecked(index) }
}

/// Squares a queen on `square` attacks: a rook's and a bishop's together.
#[inline]
pub fn queen_attacks(square: Square, occupancy: Bitboard) -> Bitboard {
    rook_attacks(square, occupancy) | bishop_attacks(square, occupancy)
}

/// Squares a rook on `square` attacks, found by walking each ray one square at
/// a time until the first occupied square (D14). Slow but obviously correct:
/// it fills the magic table and is the reference [`rook_attacks`] is tested
/// against.
///
/// ```
/// use drochess::types::{sliders::rook_attacks_by_rays as rook_attacks, Bitboard, Square};
/// let a1 = Square::new_from_algebraic_notation("a1").unwrap();
/// let a3 = Square::new_from_algebraic_notation("a3").unwrap();
/// // A rook on a1 with a blocker on a3: a2, a3 up the file, b1 to h1 along the rank.
/// let attacks = rook_attacks(a1, a3.get_mask());
/// assert_eq!(attacks.count(), 2 + 7);
/// assert!(attacks.contains(a3));
/// ```
pub fn rook_attacks_by_rays(square: Square, occupancy: Bitboard) -> Bitboard {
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
/// Squares a bishop on `square` attacks, by walking its diagonals; see
/// [`rook_attacks_by_rays`]. The reference for [`bishop_attacks`].
pub fn bishop_attacks_by_rays(square: Square, occupancy: Bitboard) -> Bitboard {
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

    /// Calls `check` with every subset of `mask` (Carry-Rippler).
    fn for_each_subset(mask: Bitboard, mut check: impl FnMut(Bitboard)) {
        let mask = mask.as_u64();
        let mut subset = 0u64;
        loop {
            check(Bitboard::new(subset));
            subset = subset.wrapping_sub(mask) & mask;
            if subset == 0 {
                break;
            }
        }
    }

    type Attacks = fn(Square, Bitboard) -> Bitboard;

    /// Checks `lookup` against ray-walking for every blocker set of every
    /// square, and also with pieces off the mask (which must change nothing).
    /// Returns how many blocker sets it checked.
    fn matches_ray_walking(
        masks: &[Bitboard; 64],
        lookup: Attacks,
        by_rays: Attacks,
        name: &str,
    ) -> usize {
        let mut checked = 0;
        for index in 0..64u8 {
            let square = Square::new(index);
            let outside = !masks[index as usize];
            for_each_subset(masks[index as usize], |blockers| {
                assert_eq!(
                    lookup(square, blockers),
                    by_rays(square, blockers),
                    "{name} on {index}, blockers {blockers:?}"
                );
                assert_eq!(
                    lookup(square, blockers | outside),
                    by_rays(square, blockers),
                    "{name} on {index}, blockers {blockers:?} plus the board edge"
                );
                checked += 1;
            });
        }
        checked
    }

    // 4 corners × 2^12, 24 edge squares × 2^11, 36 inner squares × 2^10.
    const ROOK_BLOCKER_SETS: usize = 4 * 4096 + 24 * 2048 + 36 * 1024;
    const BISHOP_BLOCKER_SETS: usize = 5248;

    #[test]
    fn magic_rook_matches_ray_walking_for_every_blocker_set() {
        let checked = matches_ray_walking(
            &ROOK_MASKS,
            rook_attacks_magic,
            rook_attacks_by_rays,
            "rook",
        );
        assert_eq!(checked, ROOK_BLOCKER_SETS);
    }

    #[test]
    fn magic_bishop_matches_ray_walking_for_every_blocker_set() {
        let checked = matches_ray_walking(
            &BISHOP_MASKS,
            bishop_attacks_magic,
            bishop_attacks_by_rays,
            "bishop",
        );
        assert_eq!(checked, BISHOP_BLOCKER_SETS);
    }

    #[cfg(feature = "pext")]
    #[test]
    fn pext_rook_matches_ray_walking_for_every_blocker_set() {
        let checked = matches_ray_walking(
            &ROOK_MASKS,
            pext::rook_attacks,
            rook_attacks_by_rays,
            "rook",
        );
        assert_eq!(checked, ROOK_BLOCKER_SETS);
    }

    #[cfg(feature = "pext")]
    #[test]
    fn pext_bishop_matches_ray_walking_for_every_blocker_set() {
        let checked = matches_ray_walking(
            &BISHOP_MASKS,
            pext::bishop_attacks,
            bishop_attacks_by_rays,
            "bishop",
        );
        assert_eq!(checked, BISHOP_BLOCKER_SETS);
    }

    #[test]
    fn pieces_outside_the_mask_change_nothing() {
        // The board edge and the slider's own square are outside the masks;
        // the full board must give the same attacks as the masked blockers.
        let full = Bitboard::new(u64::MAX);
        for index in 0..64u8 {
            let square = Square::new(index);
            assert_eq!(
                rook_attacks(square, full),
                rook_attacks_by_rays(square, full)
            );
            assert_eq!(
                bishop_attacks(square, full),
                bishop_attacks_by_rays(square, full)
            );
        }
    }

    #[test]
    fn table_spans_the_published_size() {
        // Annuss's set is published as an 88,772-entry table: the last slot
        // written is number 88,771. The table is a little longer, so every
        // index the lookup can compute is in bounds.
        let last_used = ATTACK_TABLE.iter().rposition(|a| a.is_not_empty());
        assert_eq!(last_used, Some(88_771));
        assert_eq!(ATTACK_TABLE.len(), TABLE_LEN);
    }

    #[test]
    fn bishop_stops_at_first_south_east_blocker() {
        // Bishop on c3, blocker on d2: going south-east it sees d2 but not e1.
        let attacks = bishop_attacks(sq("c3"), bb(&["d2"]));
        assert!(attacks.contains(sq("d2")));
        assert!(!attacks.contains(sq("e1")));
    }
}
