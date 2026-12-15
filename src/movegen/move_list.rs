//! [`MoveList`]: a fixed-size list of moves that lives on the stack.

use crate::types::{Move, MoveFlags, Square};
use std::ops::Deref;

/// The most moves a [`MoveList`] holds. A chess position has at most 218 legal
/// moves, so 256 leaves room for the pseudo-legal ones too.
pub const MAX_MOVES: usize = 256;

/// A list of at most [`MAX_MOVES`] moves, stored inline: 256 moves of two
/// bytes plus a length, so generating the moves of a position allocates
/// nothing on the heap (roadmap M9.5).
///
/// It dereferences to a slice, so `len`, `is_empty`, `iter`, indexing and the
/// other slice methods work on it. Iterating by value (`for m in list`) yields
/// the moves in the order they were pushed.
///
/// There is no unsafe code (D30): the array starts out filled with a placeholder
/// move, and only the first `len` entries are ever visible.
#[derive(Clone)]
pub struct MoveList {
    moves: [Move; MAX_MOVES],
    len: usize,
}

impl MoveList {
    /// An empty list.
    #[inline(always)]
    pub fn new() -> Self {
        // The placeholder is never visible: `Deref` stops at `len`.
        let filler = Move::encode(Square::new(0), Square::new(0), MoveFlags::Quiet);
        Self {
            moves: [filler; MAX_MOVES],
            len: 0,
        }
    }

    /// Adds `m` at the end. Pushing past [`MAX_MOVES`] is an internal bug and
    /// panics.
    #[inline(always)]
    pub fn push(&mut self, m: Move) {
        debug_assert!(self.len < MAX_MOVES, "MoveList overflow");
        self.moves[self.len] = m;
        self.len += 1;
    }

    /// Keeps only the moves for which `keep` returns true, in their order.
    pub fn retain(&mut self, mut keep: impl FnMut(Move) -> bool) {
        let mut kept = 0;
        for i in 0..self.len {
            let m = self.moves[i];
            if keep(m) {
                self.moves[kept] = m;
                kept += 1;
            }
        }
        self.len = kept;
    }
}

impl Default for MoveList {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for MoveList {
    type Target = [Move];
    #[inline(always)]
    fn deref(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

impl std::fmt::Debug for MoveList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// Iterator over a [`MoveList`] by value, in push order.
pub struct MoveListIntoIter {
    list: MoveList,
    next: usize,
}

impl Iterator for MoveListIntoIter {
    type Item = Move;
    #[inline(always)]
    fn next(&mut self) -> Option<Move> {
        if self.next < self.list.len {
            let m = self.list.moves[self.next];
            self.next += 1;
            Some(m)
        } else {
            None
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.list.len - self.next;
        (left, Some(left))
    }
}

impl ExactSizeIterator for MoveListIntoIter {}

impl IntoIterator for MoveList {
    type Item = Move;
    type IntoIter = MoveListIntoIter;
    #[inline(always)]
    fn into_iter(self) -> MoveListIntoIter {
        MoveListIntoIter {
            list: self,
            next: 0,
        }
    }
}

impl<'a> IntoIterator for &'a MoveList {
    type Item = &'a Move;
    type IntoIter = std::slice::Iter<'a, Move>;
    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mv(from: u8, to: u8) -> Move {
        Move::encode(Square::new(from), Square::new(to), MoveFlags::Quiet)
    }

    #[test]
    fn starts_empty() {
        let list = MoveList::new();
        assert!(list.is_empty());
        assert_eq!(list.len(), 0);
        assert_eq!(list.into_iter().count(), 0);
    }

    #[test]
    fn push_len_and_iteration_keep_order() {
        let mut list = MoveList::new();
        for i in 0..10 {
            list.push(mv(i, i + 1));
        }
        assert_eq!(list.len(), 10);
        assert!(!list.is_empty());
        assert_eq!(list[3], mv(3, 4));
        let by_ref: Vec<Move> = (&list).into_iter().copied().collect();
        let by_value: Vec<Move> = list.clone().into_iter().collect();
        let expected: Vec<Move> = (0..10).map(|i| mv(i, i + 1)).collect();
        assert_eq!(by_ref, expected);
        assert_eq!(by_value, expected);
    }

    #[test]
    fn retain_keeps_order() {
        let mut list = MoveList::new();
        for i in 0..8 {
            list.push(mv(i, i + 1));
        }
        list.retain(|m| m.get_from_square().get_index() % 2 == 0);
        let kept: Vec<Move> = list.into_iter().collect();
        assert_eq!(kept, vec![mv(0, 1), mv(2, 3), mv(4, 5), mv(6, 7)]);
    }

    #[test]
    fn holds_max_moves() {
        let mut list = MoveList::new();
        for i in 0..MAX_MOVES {
            list.push(mv((i % 64) as u8, 0));
        }
        assert_eq!(list.len(), MAX_MOVES);
    }

    #[test]
    #[should_panic]
    fn overflow_panics() {
        let mut list = MoveList::new();
        for _ in 0..=MAX_MOVES {
            list.push(mv(0, 1));
        }
    }
}
