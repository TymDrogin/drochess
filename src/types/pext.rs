//! Slider attacks by **PEXT** (roadmap M9.2), the opt-in alternative to magic
//! bitboards, compiled only with the `pext` Cargo feature.
//!
//! BMI2's `pext` instruction ("parallel bits extract") takes the bits of the
//! occupancy that sit under a slider's blocker mask and packs them together
//! at the bottom of a word. With `n` squares in the mask, that gives a number
//! below `2^n`, a perfect index for that square's blocker sets: no magic
//! numbers, no multiply, no collisions. Each square has its own slice of a
//! shared table, 2^n entries long, filled at start-up from the ray-walking
//! functions, the same way as the magic table. See
//! <https://www.chessprogramming.org/BMI2#PEXTBitboards>.
//!
//! Calling `pext` on a CPU without BMI2 would be undefined behaviour, so this
//! module only exists when the build enables BMI2 for the whole program
//! (`RUSTFLAGS="-C target-feature=+bmi2,+popcnt"` or `-C target-cpu=native`); with
//! `pext` on and BMI2 off, the build stops with an error. [`check_cpu`] then
//! refuses to start on a CPU without BMI2, as a friendly message instead of
//! a crash.

use std::arch::x86_64::_pext_u64;
use std::sync::LazyLock;

use crate::types::attacks::{BISHOP_MASKS, ROOK_MASKS};
use crate::types::geometry::BOARD_NUM_OF_SQUARES;
use crate::types::sliders::{bishop_attacks_by_rays, rook_attacks_by_rays};
use crate::types::{Bitboard, Square};

/// Where each square's slice starts in [`PEXT_TABLE`], rooks first: rook
/// square `sq` at `ROOK_OFFSETS[sq]`, bishop square `sq` at
/// `BISHOP_OFFSETS[sq]`. Each slice is `2^(squares in the mask)` long.
const ROOK_OFFSETS: [usize; BOARD_NUM_OF_SQUARES] = offsets(&ROOK_MASKS, 0);
const BISHOP_OFFSETS: [usize; BOARD_NUM_OF_SQUARES] = offsets(&BISHOP_MASKS, ROOK_LEN);

/// Total rook entries: 102,400 (4 corners × 2^12, 24 edges × 2^11, 36 inner
/// squares × 2^10).
const ROOK_LEN: usize = slices_len(&ROOK_MASKS);
/// Length of the whole table: rooks then bishops (5,248 bishop entries),
/// 107,648 entries in all, about 861 KB.
pub(super) const PEXT_TABLE_LEN: usize = ROOK_LEN + slices_len(&BISHOP_MASKS);

const fn slice_len(mask: Bitboard) -> usize {
    1 << mask.as_u64().count_ones()
}

const fn slices_len(masks: &[Bitboard; BOARD_NUM_OF_SQUARES]) -> usize {
    let mut total = 0;
    let mut sq = 0;
    while sq < BOARD_NUM_OF_SQUARES {
        total += slice_len(masks[sq]);
        sq += 1;
    }
    total
}

const fn offsets(
    masks: &[Bitboard; BOARD_NUM_OF_SQUARES],
    start: usize,
) -> [usize; BOARD_NUM_OF_SQUARES] {
    let mut result = [0; BOARD_NUM_OF_SQUARES];
    let mut next = start;
    let mut sq = 0;
    while sq < BOARD_NUM_OF_SQUARES {
        result[sq] = next;
        next += slice_len(masks[sq]);
        sq += 1;
    }
    result
}

// Every index a lookup can compute is below PEXT_TABLE_LEN, checked at
// compile time: `pext(occ, mask)` has at most `popcount(mask)` bits, so it is
// below the slice length, and every slice ends inside the table.
const _: () = {
    let mut sq = 0;
    while sq < BOARD_NUM_OF_SQUARES {
        assert!(ROOK_OFFSETS[sq] + slice_len(ROOK_MASKS[sq]) <= PEXT_TABLE_LEN);
        assert!(BISHOP_OFFSETS[sq] + slice_len(BISHOP_MASKS[sq]) <= PEXT_TABLE_LEN);
        sq += 1;
    }
};

/// The PEXT attack table for rooks and bishops. Built on first use, or by
/// [`init`].
static PEXT_TABLE: LazyLock<Box<[Bitboard]>> = LazyLock::new(build_table);

/// Stops the engine with a clear message if this CPU lacks BMI2, which this
/// build was compiled to require. Called by [`init`], so before any lookup.
pub(super) fn check_cpu() {
    if !std::arch::is_x86_feature_detected!("bmi2") {
        eprintln!(
            "This drochess was built with the `pext` feature, which needs a CPU \
             with BMI2 (Intel Haswell or AMD Excavator and later). Use the \
             standard build instead."
        );
        std::process::exit(1);
    }
}

/// Fills the PEXT table now instead of on first use.
pub(super) fn init() {
    LazyLock::force(&PEXT_TABLE);
}

fn build_table() -> Box<[Bitboard]> {
    let mut table = vec![Bitboard::EMPTY; PEXT_TABLE_LEN].into_boxed_slice();
    for index in 0..BOARD_NUM_OF_SQUARES {
        let square = Square::new(index as u8);
        fill_slice(
            &mut table[ROOK_OFFSETS[index]..],
            square,
            ROOK_MASKS[index],
            rook_attacks_by_rays,
        );
        fill_slice(
            &mut table[BISHOP_OFFSETS[index]..],
            square,
            BISHOP_MASKS[index],
            bishop_attacks_by_rays,
        );
    }
    table
}

/// Writes the attacks for every subset of `mask` into the slice starting at
/// `slice[0]`.
fn fill_slice(
    slice: &mut [Bitboard],
    square: Square,
    mask: Bitboard,
    by_rays: fn(Square, Bitboard) -> Bitboard,
) {
    // Walk all subsets of the mask ("Carry-Rippler"), starting and ending at 0.
    let mask = mask.as_u64();
    let mut subset = 0u64;
    loop {
        slice[pext(subset, mask)] = by_rays(square, Bitboard::new(subset));
        subset = subset.wrapping_sub(mask) & mask;
        if subset == 0 {
            break;
        }
    }
}

#[inline(always)]
fn pext(occupancy: u64, mask: u64) -> usize {
    // SAFETY: this module is compiled only with `target_feature = "bmi2"`
    // (see the `cfg` on `mod pext` in types/mod.rs), so the whole program is
    // built for CPUs with BMI2, and `check_cpu` stops it at start-up on any
    // other CPU.
    (unsafe { _pext_u64(occupancy, mask) }) as usize
}

/// Squares a rook on `square` attacks, by a PEXT lookup.
#[inline]
pub(super) fn rook_attacks(square: Square, occupancy: Bitboard) -> Bitboard {
    let sq = square.get_index();
    let index = ROOK_OFFSETS[sq] + pext(occupancy.as_u64(), ROOK_MASKS[sq].as_u64());
    // SAFETY: `pext` returns at most `popcount(mask)` bits, so `index` is below
    // `ROOK_OFFSETS[sq] + slice_len(ROOK_MASKS[sq])`, which the compile-time
    // check above proves is at most PEXT_TABLE_LEN, the table's length.
    unsafe { *PEXT_TABLE.get_unchecked(index) }
}

/// Squares a bishop on `square` attacks, by a PEXT lookup.
#[inline]
pub(super) fn bishop_attacks(square: Square, occupancy: Bitboard) -> Bitboard {
    let sq = square.get_index();
    let index = BISHOP_OFFSETS[sq] + pext(occupancy.as_u64(), BISHOP_MASKS[sq].as_u64());
    // SAFETY: as in `rook_attacks`, with the bishop slices.
    unsafe { *PEXT_TABLE.get_unchecked(index) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_one_entry_per_blocker_set() {
        assert_eq!(ROOK_LEN, 102_400);
        assert_eq!(PEXT_TABLE_LEN, 102_400 + 5_248);
        assert_eq!(PEXT_TABLE.len(), PEXT_TABLE_LEN);
        // Every entry is written: no slider ever attacks nothing.
        assert!(PEXT_TABLE.iter().all(|a| a.is_not_empty()));
    }
}
