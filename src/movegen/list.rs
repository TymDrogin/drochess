//! A move list that lives on the stack, with each move's ordering key stored
//! next to it.
//!
//! Search makes one list per position. A `Vec` costs a heap allocation and a
//! free each time; this is a fixed array, so making one costs nothing but
//! the stack space. Stockfish (`ExtMove`), Weiss and Viridithas do the same.
//!
//! The key is the move's ordering score ([`crate::search`] fills it in once
//! per move, then sorts by it), so sorting never looks at the board again.

use crate::types::Move;
use std::mem::MaybeUninit;
use std::ops::Index;

/// How many moves a list holds. The most any legal chess position has is
/// 218, so 256 is the next round number above it, with room for pseudo-legal
/// moves that leave the king in check. A hand-made FEN with many extra
/// queens can have more; pushing past the 256th move panics, in every build,
/// rather than silently dropping moves.
pub const MAX_MOVES: usize = 256;

/// A move and its ordering key. 4 bytes: the list is 1 KiB.
#[derive(Clone, Copy, Debug)]
pub struct ScoredMove {
    /// The move.
    pub mv: Move,
    /// A higher key is searched first; 0 until the list is ordered.
    pub key: u16,
}

/// Up to [`MAX_MOVES`] moves, in an array.
#[derive(Clone)]
pub struct MoveList {
    /// Only the first `len` entries are initialised.
    entries: [MaybeUninit<ScoredMove>; MAX_MOVES],
    len: usize,
}

impl MoveList {
    /// An empty list.
    #[inline]
    pub fn new() -> Self {
        Self {
            entries: [MaybeUninit::uninit(); MAX_MOVES],
            len: 0,
        }
    }

    /// A list of `moves`, in the same order.
    pub fn from_moves(moves: &[Move]) -> Self {
        let mut list = Self::new();
        for &m in moves {
            list.push(m);
        }
        list
    }

    /// Adds `m` with key 0.
    ///
    /// # Panics
    /// If the list already holds [`MAX_MOVES`] moves, in every build.
    #[inline(always)]
    pub fn push(&mut self, m: Move) {
        assert!(
            self.len < MAX_MOVES,
            "move list overflow: more than {MAX_MOVES} moves in one position"
        );
        self.entries[self.len] = MaybeUninit::new(ScoredMove { mv: m, key: 0 });
        self.len += 1;
    }

    /// How many moves the list holds.
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the list holds no moves.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The entries, moves with keys.
    #[inline]
    pub fn as_slice(&self) -> &[ScoredMove] {
        // SAFETY: the first `len` entries are initialised (see `push`), and
        // `MaybeUninit<T>` has the layout of `T`.
        unsafe { std::slice::from_raw_parts(self.entries.as_ptr().cast(), self.len) }
    }

    /// The entries, to sort or reorder them.
    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [ScoredMove] {
        // SAFETY: as in `as_slice`.
        unsafe { std::slice::from_raw_parts_mut(self.entries.as_mut_ptr().cast(), self.len) }
    }

    /// The moves, in list order.
    #[inline]
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Move> + '_ {
        self.as_slice().iter().map(|e| e.mv)
    }

    /// The first move, if any.
    pub fn first(&self) -> Option<Move> {
        self.as_slice().first().map(|e| e.mv)
    }

    /// Whether `m` is in the list.
    pub fn contains(&self, m: Move) -> bool {
        self.iter().any(|x| x == m)
    }

    /// Keeps the moves for which `keep` is true, in order.
    pub fn retain(&mut self, mut keep: impl FnMut(Move) -> bool) {
        let mut kept = 0;
        for i in 0..self.len {
            let entry = self.as_slice()[i];
            if keep(entry.mv) {
                self.entries[kept] = MaybeUninit::new(entry);
                kept += 1;
            }
        }
        self.len = kept;
    }

    /// The moves as a `Vec`.
    pub fn to_vec(&self) -> Vec<Move> {
        self.iter().collect()
    }
}

impl Default for MoveList {
    fn default() -> Self {
        Self::new()
    }
}

impl Index<usize> for MoveList {
    type Output = Move;
    #[inline]
    fn index(&self, i: usize) -> &Move {
        &self.as_slice()[i].mv
    }
}

/// Equal when the moves are equal and in the same order; keys don't count.
impl PartialEq for MoveList {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl std::fmt::Debug for MoveList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<'a> IntoIterator for &'a MoveList {
    type Item = Move;
    type IntoIter = std::iter::Map<std::slice::Iter<'a, ScoredMove>, fn(&ScoredMove) -> Move>;
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter().map(|e| e.mv)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{MoveFlags, Square};

    fn mv(from: u8, to: u8) -> Move {
        Move::encode(Square::new(from), Square::new(to), MoveFlags::Quiet)
    }

    #[test]
    fn push_retain_and_order() {
        let mut list = MoveList::new();
        assert!(list.is_empty());
        for i in 1..=5u8 {
            list.push(mv(i, i + 8));
        }
        list.retain(|m| m.get_from_square() != Square::new(3));
        assert_eq!(list.to_vec(), [mv(1, 9), mv(2, 10), mv(4, 12), mv(5, 13)]);
        assert_eq!(
            (list[2], list.first(), list.len()),
            (mv(4, 12), Some(mv(1, 9)), 4)
        );
        assert!(list.contains(mv(5, 13)) && !list.contains(mv(3, 11)));
    }

    #[test]
    fn a_full_list_holds_the_256_moves_pushed() {
        let mut list = MoveList::new();
        for i in 0..MAX_MOVES {
            list.push(mv((i % 64) as u8, (i / 64) as u8 + 1));
        }
        assert_eq!(list.len(), MAX_MOVES);
    }

    #[test]
    #[should_panic(expected = "move list overflow")]
    fn pushing_past_the_capacity_panics() {
        let mut list = MoveList::new();
        for i in 0..=MAX_MOVES {
            list.push(mv((i % 64) as u8, (i / 64) as u8 + 1));
        }
    }
}
