use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};

use crate::types::Square;

/// A set of squares, one bit per square (bit 0 = a1, bit 63 = h8).
///
/// A newtype over `u64` (D8): it costs nothing at runtime, but a bitboard can't
/// be mixed up with another number by accident. Precomputed tables are built
/// from raw `u64` values inside `const fn` generators, because operator traits
/// can't be used in a `const` context on stable Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
#[repr(transparent)]
pub struct Bitboard(u64);

impl Bitboard {
    /// The empty set: no squares.
    pub const EMPTY: Bitboard = Bitboard(0);

    /// Wraps raw bits (bit `i` = square `i`) as a bitboard.
    #[inline(always)]
    pub const fn new(bits: u64) -> Self {
        Self(bits)
    }

    /// The raw bits, for `const` code and hashing.
    #[inline(always)]
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    /// True when no square is set.
    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// True when at least one square is set.
    #[inline(always)]
    pub const fn is_not_empty(self) -> bool {
        self.0 != 0
    }

    /// True when `square` is in the set.
    #[inline(always)]
    pub const fn contains(self, square: Square) -> bool {
        self.0 & square.get_mask().0 != 0
    }

    /// Number of squares in the set (a single `popcnt` instruction on modern CPUs).
    #[inline(always)]
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// The lowest set square, if any, without removing it.
    ///
    /// `trailing_zeros` counts the zero bits below the lowest one bit, which is
    /// exactly that square's index (one `tzcnt` instruction).
    #[inline(always)]
    pub const fn lsb(self) -> Option<Square> {
        if self.0 == 0 {
            None
        } else {
            Some(Square::new(self.0.trailing_zeros() as u8))
        }
    }

    /// Removes the lowest set square and returns it, or `None` when empty.
    ///
    /// The trick: `x & (x - 1)` clears the lowest one bit. Subtracting one
    /// turns the lowest one into a zero and every zero below it into a one;
    /// the AND then keeps all higher bits and drops the rest. For example
    /// `0b1011_0100 & 0b1011_0011 = 0b1011_0000`.
    /// See <https://www.chessprogramming.org/General_Setwise_Operations#LS1BReset>.
    #[inline(always)]
    pub fn pop_lsb(&mut self) -> Option<Square> {
        let square = self.lsb()?;
        self.0 &= self.0 - 1;
        Some(square)
    }
}

/// Iterating a bitboard yields its squares from a1 towards h8.
impl Iterator for Bitboard {
    type Item = Square;

    #[inline(always)]
    fn next(&mut self) -> Option<Square> {
        self.pop_lsb()
    }

    #[inline(always)]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.count() as usize;
        (n, Some(n))
    }
}

impl ExactSizeIterator for Bitboard {}

macro_rules! impl_bit_op {
    ($trait:ident, $method:ident, $assign_trait:ident, $assign_method:ident, $op:tt) => {
        impl $trait for Bitboard {
            type Output = Bitboard;

            #[inline(always)]
            fn $method(self, rhs: Bitboard) -> Bitboard {
                Bitboard(self.0 $op rhs.0)
            }
        }

        impl $assign_trait for Bitboard {
            #[inline(always)]
            fn $assign_method(&mut self, rhs: Bitboard) {
                self.0 = self.0 $op rhs.0;
            }
        }
    };
}

impl_bit_op!(BitAnd, bitand, BitAndAssign, bitand_assign, &);
impl_bit_op!(BitOr, bitor, BitOrAssign, bitor_assign, |);
impl_bit_op!(BitXor, bitxor, BitXorAssign, bitxor_assign, ^);

impl Not for Bitboard {
    type Output = Bitboard;

    #[inline(always)]
    fn not(self) -> Bitboard {
        Bitboard(!self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(name: &str) -> Square {
        Square::new_from_algebraic_notation(name).unwrap()
    }

    #[test]
    fn iterates_squares_in_order() {
        let bb = sq("h8").get_mask() | sq("a1").get_mask() | sq("e4").get_mask();
        let squares: Vec<Square> = bb.collect();
        assert_eq!(squares, vec![sq("a1"), sq("e4"), sq("h8")]);
        assert_eq!(bb.len(), 3);
    }

    #[test]
    fn pop_lsb_removes_lowest_square() {
        let mut bb = sq("c3").get_mask() | sq("b2").get_mask();
        assert_eq!(bb.pop_lsb(), Some(sq("b2")));
        assert_eq!(bb, sq("c3").get_mask());
        assert_eq!(bb.pop_lsb(), Some(sq("c3")));
        assert_eq!(bb.pop_lsb(), None);
        assert!(bb.is_empty());
    }

    #[test]
    fn operators_match_raw_bits() {
        let a = Bitboard::new(0b1100);
        let b = Bitboard::new(0b1010);
        assert_eq!((a & b).as_u64(), 0b1000);
        assert_eq!((a | b).as_u64(), 0b1110);
        assert_eq!((a ^ b).as_u64(), 0b0110);
        assert_eq!((!a).as_u64(), !0b1100u64);
        assert!(a.contains(Square::new(2)));
        assert!(!a.contains(Square::new(0)));
    }
}
