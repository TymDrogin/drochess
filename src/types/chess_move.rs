//! [`Move`]: a chess move packed into 16 bits, and its [`MoveFlags`].

use crate::types::{PieceType, Square};
use std::fmt::{self, Display};

const MOVE_TO_OFFSET: u16 = 6;
const FLAGS_OFFSET: u16 = 12;

const PROMOTION_FLAG_MASK: u8 = 0b1000;
const CAPTURE_FLAG_MASK: u8 = 0b0100;

const PROMO_CAPTURE_FLAGS_MASK: u8 = PROMOTION_FLAG_MASK | CAPTURE_FLAG_MASK;

const INDEX_MASK: u16 = 0b111111;
const FLAGS_MASK: u16 = 0b001111;

/// A move packed into 16 bits, the same layout as in many engines (and
/// described on the chessprogramming wiki):
///
/// ```text
///  bits 15..12   11..6   5..0
///       flags    to      from
/// ```
///
/// Six bits hold a square index (0 to 63) and four bits hold [`MoveFlags`].
/// Two bytes per move keep move lists small and cheap to copy, and the flags
/// tell `make_move` what kind of move it is without looking at the board.
/// See <https://www.chessprogramming.org/Encoding_Moves#From-To_Based>.
///
/// The moving piece is not stored: it is whatever stands on the from square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move(u16);
impl Move {
    /// Packs a from square, a to square and flags into a move.
    #[inline(always)]
    pub fn encode(from: Square, to: Square, flags: MoveFlags) -> Move {
        Self(
            (from.get_index() as u16)
                | (to.get_index() as u16) << MOVE_TO_OFFSET
                | (flags as u16) << FLAGS_OFFSET,
        )
    }
    /// Unpacks the move into its from square, to square and flags.
    #[inline(always)]
    pub fn decode(&self) -> (Square, Square, MoveFlags) {
        (
            self.get_from_square(),
            self.get_to_square(),
            self.get_flags(),
        )
    }

    /// The move in UCI notation: from and to squares, plus the promotion
    /// piece in lower case, such as `e2e4` or `e7e8q`. Castling is the king's
    /// move (`e1g1`).
    pub fn to_uci(&self) -> String {
        let promotion = match self.get_flags().get_promotion_piece() {
            Some(PieceType::Knight) => "n",
            Some(PieceType::Bishop) => "b",
            Some(PieceType::Rook) => "r",
            Some(PieceType::Queen) => "q",
            _ => "",
        };
        format!(
            "{}{}{}",
            self.get_from_square().to_algebraic_notation(),
            self.get_to_square().to_algebraic_notation(),
            promotion
        )
    }

    /// The square the piece moves from (bits 0 to 5).
    #[inline(always)]
    pub fn get_from_square(&self) -> Square {
        Square::new((self.0 & INDEX_MASK) as u8)
    }
    /// The square the piece moves to (bits 6 to 11).
    #[inline(always)]
    pub fn get_to_square(&self) -> Square {
        Square::new(((self.0 >> MOVE_TO_OFFSET) & INDEX_MASK) as u8)
    }
    /// The kind of move (bits 12 to 15).
    #[inline(always)]
    pub fn get_flags(&self) -> MoveFlags {
        // A Move is only built by `encode`, which takes a valid MoveFlags,
        // so the stored flag is always one of the 14 used values.
        MoveFlags::from_u8(self.get_flags_as_u8()).expect("Move holds a valid flag")
    }

    #[inline(always)]
    fn get_flags_as_u8(&self) -> u8 {
        ((self.0 >> FLAGS_OFFSET) & FLAGS_MASK) as u8
    }

    /// True for a plain move that captures nothing and is not special
    /// (not a double pawn push, castle or promotion).
    #[inline(always)]
    pub fn is_quiet(&self) -> bool {
        let flags = self.get_flags_as_u8();
        flags == MoveFlags::Quiet as u8
    }

    /// True for castling on either side.
    #[inline(always)]
    pub fn is_castle(&self) -> bool {
        let flags = self.get_flags_as_u8();
        (flags == MoveFlags::KingCastle as u8) || (flags == MoveFlags::QueenCastle as u8)
    }

    /// True for any capture, including en passant and capturing promotions
    /// (all of them have the capture bit, `0b0100`, set).
    #[inline(always)]
    pub fn is_capture(&self) -> bool {
        let flags = self.get_flags_as_u8();
        (flags & CAPTURE_FLAG_MASK) != 0
    }
    /// True for an en passant capture.
    #[inline(always)]
    pub fn is_ep_capture(&self) -> bool {
        let flags = self.get_flags_as_u8();
        flags == MoveFlags::EpCapture as u8
    }

    /// True for any promotion, capturing or not (the promotion bit, `0b1000`).
    #[inline(always)]
    pub fn is_promotion(&self) -> bool {
        let flags = self.get_flags_as_u8();
        (flags & PROMOTION_FLAG_MASK) != 0
    }
    /// True for a promotion that also captures (both high bits set).
    #[inline(always)]
    pub fn is_promo_capture(&self) -> bool {
        let flags = self.get_flags_as_u8();
        (flags & PROMO_CAPTURE_FLAGS_MASK) == PROMO_CAPTURE_FLAGS_MASK
    }
    /// True for the moves quiescence search plays (D35): every capture
    /// (en passant and capturing promotions included) and a promotion to a
    /// queen that captures nothing.
    #[inline(always)]
    pub fn is_capture_or_queen_promotion(&self) -> bool {
        self.is_capture() || self.get_flags_as_u8() == MoveFlags::QueenPromotion as u8
    }
}

/// The kind of a move, stored in the top four bits of a [`Move`].
///
/// The values are chosen so that single bits answer common questions:
///
/// | bit      | meaning when set |
/// |----------|------------------|
/// | `0b1000` | promotion        |
/// | `0b0100` | capture          |
/// | `0b0011` | for promotions, the piece: knight, bishop, rook, queen (0 to 3) |
///
/// So "is this a capture?" is one AND, with no list of cases. Values 6 and 7
/// are unused. This is the scheme from
/// <https://www.chessprogramming.org/Encoding_Moves#From-To_Based>.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MoveFlags {
    /// A plain move to an empty square.
    Quiet = 0b0000,
    /// A pawn moving two squares from its starting rank; sets the en passant square.
    DoublePawnPush = 0b0001,

    /// Castling on the king's side (`O-O`); stored as the king's move.
    KingCastle = 0b0010,
    /// Castling on the queen's side (`O-O-O`); stored as the king's move.
    QueenCastle = 0b0011,

    /// Captures the piece on the to square.
    Capture = 0b0100,
    /// En passant: captures the pawn *behind* the to square.
    EpCapture = 0b0101,

    /// Pawn reaches the last rank and becomes a knight.
    KnightPromotion = 0b1000,
    /// Pawn reaches the last rank and becomes a bishop.
    BishopPromotion = 0b1001,
    /// Pawn reaches the last rank and becomes a rook.
    RookPromotion = 0b1010,
    /// Pawn reaches the last rank and becomes a queen.
    QueenPromotion = 0b1011,

    /// Pawn captures onto the last rank and becomes a knight.
    KnightPromoCapture = 0b1100,
    /// Pawn captures onto the last rank and becomes a bishop.
    BishopPromoCapture = 0b1101,
    /// Pawn captures onto the last rank and becomes a rook.
    RookPromoCapture = 0b1110,
    /// Pawn captures onto the last rank and becomes a queen.
    QueenPromoCapture = 0b1111,
}
impl MoveFlags {
    /// Returns the flag for a 4-bit value, or `None` for the unused values
    /// 6 and 7 and anything above 15.
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0b0000 => MoveFlags::Quiet,

            0b0001 => MoveFlags::DoublePawnPush,

            0b0010 => MoveFlags::KingCastle,
            0b0011 => MoveFlags::QueenCastle,

            0b0100 => MoveFlags::Capture,
            0b0101 => MoveFlags::EpCapture,

            0b1000 => MoveFlags::KnightPromotion,
            0b1001 => MoveFlags::BishopPromotion,
            0b1010 => MoveFlags::RookPromotion,
            0b1011 => MoveFlags::QueenPromotion,

            0b1100 => MoveFlags::KnightPromoCapture,
            0b1101 => MoveFlags::BishopPromoCapture,
            0b1110 => MoveFlags::RookPromoCapture,
            0b1111 => MoveFlags::QueenPromoCapture,
            _ => return None,
        })
    }
    /// The piece a pawn promotes to, or `None` when the move is not a promotion.
    pub fn get_promotion_piece(&self) -> Option<PieceType> {
        match self {
            MoveFlags::QueenPromotion | MoveFlags::QueenPromoCapture => Some(PieceType::Queen),
            MoveFlags::KnightPromotion | MoveFlags::KnightPromoCapture => Some(PieceType::Knight),
            MoveFlags::BishopPromotion | MoveFlags::BishopPromoCapture => Some(PieceType::Bishop),
            MoveFlags::RookPromotion | MoveFlags::RookPromoCapture => Some(PieceType::Rook),
            _ => None,
        }
    }
}

impl Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "Type: {0}, from {1} to {2}",
            self.get_flags(),
            self.decode().0.to_algebraic_notation(),
            self.decode().1.to_algebraic_notation()
        )?;

        Ok(())
    }
}
impl fmt::Display for MoveFlags {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s = match *self {
            MoveFlags::Quiet => "Quiet",
            MoveFlags::DoublePawnPush => "Double Pawn Push",
            MoveFlags::KingCastle => "King Castle",
            MoveFlags::QueenCastle => "Queen Castle",
            MoveFlags::Capture => "Capture",
            MoveFlags::EpCapture => "En Passant Capture",
            MoveFlags::KnightPromotion => "Knight Promotion",
            MoveFlags::BishopPromotion => "Bishop Promotion",
            MoveFlags::RookPromotion => "Rook Promotion",
            MoveFlags::QueenPromotion => "Queen Promotion",
            MoveFlags::KnightPromoCapture => "Knight Promotion Capture",
            MoveFlags::BishopPromoCapture => "Bishop Promotion Capture",
            MoveFlags::RookPromoCapture => "Rook Promotion Capture",
            MoveFlags::QueenPromoCapture => "Queen Promotion Capture",
        };
        write!(f, "{}", s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unused_flags_do_not_panic() {
        for value in [6u8, 7, 16, 255] {
            assert_eq!(MoveFlags::from_u8(value), None, "flag {value}");
        }
    }

    #[test]
    fn used_flags_round_trip() {
        for value in (0u8..16).filter(|v| *v != 6 && *v != 7) {
            let flag = MoveFlags::from_u8(value).unwrap();
            assert_eq!(flag as u8, value);
        }
    }

    #[test]
    fn uci_notation() {
        let sq = |name| Square::new_from_algebraic_notation(name).unwrap();
        let e2e4 = Move::encode(sq("e2"), sq("e4"), MoveFlags::DoublePawnPush);
        assert_eq!(e2e4.to_uci(), "e2e4");
        let promotion = Move::encode(sq("e7"), sq("d8"), MoveFlags::KnightPromoCapture);
        assert_eq!(promotion.to_uci(), "e7d8n");
        let castle = Move::encode(sq("e8"), sq("c8"), MoveFlags::QueenCastle);
        assert_eq!(castle.to_uci(), "e8c8");
    }
}
