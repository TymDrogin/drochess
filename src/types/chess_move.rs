use crate::types::{PieceType, Square};
use std::collections::HashMap;
use std::fmt::{self, Display};

const MOVE_TO_OFFSET: u16 = 6;
const FLAGS_OFFSET: u16 = 12;

const PROMOTION_FLAG_MASK: u8 = 0b1000;
const CAPTURE_FLAG_MASK: u8 = 0b0100;
const SPECIAL1_FLAG_MASK: u8 = 0b0010;
const SPECIAL2_FLAG_MASK: u8 = 0b0001;

const PROMO_CAPTURE_FLAGS_MASK: u8 = PROMOTION_FLAG_MASK | CAPTURE_FLAG_MASK;

const INDEX_MASK: u16 = 0b111111;
const FLAGS_MASK: u16 = 0b001111;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move(u16);
impl Move {
    #[inline(always)]
    pub fn encode(from: Square, to: Square, flags: MoveFlags) -> Move {
        Self(
            (from.get_index() as u16)
                | (to.get_index() as u16) << MOVE_TO_OFFSET
                | (flags as u16) << FLAGS_OFFSET,
        )
    }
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

    #[inline(always)]
    pub fn get_from_square(&self) -> Square {
        Square::new((self.0 & INDEX_MASK) as u8)
    }
    #[inline(always)]
    pub fn get_to_square(&self) -> Square {
        Square::new(((self.0 >> MOVE_TO_OFFSET) & INDEX_MASK) as u8)
    }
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

    #[inline(always)]
    pub fn is_quiet(&self) -> bool {
        let flags = self.get_flags_as_u8();
        flags == MoveFlags::Quiet as u8
    }

    #[inline(always)]
    pub fn is_castle(&self) -> bool {
        let flags = self.get_flags_as_u8();
        (flags == MoveFlags::KingCastle as u8) || (flags == MoveFlags::QueenCastle as u8)
    }

    #[inline(always)]
    pub fn is_capture(&self) -> bool {
        let flags = self.get_flags_as_u8();
        (flags & CAPTURE_FLAG_MASK) != 0
    }
    #[inline(always)]
    pub fn is_ep_capture(&self) -> bool {
        let flags = self.get_flags_as_u8();
        flags == MoveFlags::EpCapture as u8
    }

    #[inline(always)]
    pub fn is_promotion(&self) -> bool {
        let flags = self.get_flags_as_u8();
        (flags & PROMOTION_FLAG_MASK) != 0
    }
    #[inline(always)]
    pub fn is_promo_capture(&self) -> bool {
        let flags = self.get_flags_as_u8();
        (flags & PROMO_CAPTURE_FLAGS_MASK) == PROMO_CAPTURE_FLAGS_MASK
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MoveFlags {
    // QUIET
    Quiet = 0b0000,          // 0
    DoublePawnPush = 0b0001, // 1

    // CASTLE
    KingCastle = 0b0010,  // 2
    QueenCastle = 0b0011, // 3

    // CAPTURE
    Capture = 0b0100,   // 4
    EpCapture = 0b0101, // 5

    // QUIET PROMOTIONS
    KnightPromotion = 0b1000, // 8
    BishopPromotion = 0b1001, // 9
    RookPromotion = 0b1010,   // 10
    QueenPromotion = 0b1011,  // 11

    // CAPTURE PROMOTIONS
    KnightPromoCapture = 0b1100, // 12
    BishopPromoCapture = 0b1101, // 13
    RookPromoCapture = 0b1110,   // 14
    QueenPromoCapture = 0b1111,  // 15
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
    pub fn get_promotion_piece(&self) -> Option<PieceType> {
        match &self {
            MoveFlags::QueenPromotion | MoveFlags::QueenPromoCapture => {
                return Some(PieceType::Queen)
            }
            MoveFlags::KnightPromotion | MoveFlags::KnightPromoCapture => {
                return Some(PieceType::Knight)
            }
            MoveFlags::BishopPromotion | MoveFlags::BishopPromoCapture => {
                return Some(PieceType::Bishop)
            }
            MoveFlags::RookPromotion | MoveFlags::RookPromoCapture => return Some(PieceType::Rook),
            _ => return None,
        };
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
pub struct MoveDisplayWrapper(pub Vec<Move>);
impl Display for MoveDisplayWrapper {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut grouped_moves: HashMap<String, Vec<&Move>> = HashMap::new();

        writeln!(f)?;

        for m in &self.0 {
            grouped_moves
                .entry(m.get_from_square().to_algebraic_notation())
                .or_insert_with(Vec::new)
                .push(m);
        }

        for (from, moves) in &grouped_moves {
            writeln!(f, "From: {}", from)?;
            for m in moves {
                // Use the existing Display implementation for Move
                writeln!(f, "- {}", m)?;
            }
        }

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
