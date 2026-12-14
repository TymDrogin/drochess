use crate::types::Bitboard;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Square(u8);
impl Square {
    pub const fn new(index: u8) -> Self {
        assert!(
            index <= 63,
            "Attempted to create square with index more than max of 63"
        );
        Self(index)
    }
    #[inline(always)]
    pub const fn new_from_file_rank(file: u8, rank: u8) -> Square {
        if rank > 7 || file > 7 {
            panic!("Attempted to create square with file or rank more than max of 7");
        }

        let rank_file_as_index: u8 = (rank << 3) + file;
        Square(rank_file_as_index)
    }
    pub fn new_from_algebraic_notation(coords: &str) -> Option<Square> {
        let file = match coords.chars().nth(0).unwrap() {
            'a' => 0,
            'b' => 1,
            'c' => 2,
            'd' => 3,
            'e' => 4,
            'f' => 5,
            'g' => 6,
            'h' => 7,
            _ => return None,
        };
        let rank = match coords.chars().nth(1).unwrap() {
            '1' => 0,
            '2' => 1,
            '3' => 2,
            '4' => 3,
            '5' => 4,
            '6' => 5,
            '7' => 6,
            '8' => 7,
            _ => return None,
        };
        Some(Self::new_from_file_rank(file, rank))
    }
    #[inline(always)]
    pub const fn get_index(&self) -> usize {
        self.0 as usize
    }
    #[inline(always)]
    pub const fn get_file(&self) -> u8 {
        self.0 & 7
    }
    #[inline(always)]
    pub const fn get_rank(&self) -> u8 {
        self.0 >> 3
    }
    pub const fn get_file_rank(&self) -> (u8, u8) {
        let rank: u8 = self.0 >> 3;
        let file: u8 = self.0 & 7;

        (file, rank)
    }
    pub fn to_algebraic_notation(&self) -> String {
        let (file, rank) = self.get_file_rank();

        let file_char = match file {
            0 => 'a',
            1 => 'b',
            2 => 'c',
            3 => 'd',
            4 => 'e',
            5 => 'f',
            6 => 'g',
            7 => 'h',
            _ => unreachable!(), // Since file is guaranteed to be within 0..7
        };

        let rank_char = match rank {
            0 => '1',
            1 => '2',
            2 => '3',
            3 => '4',
            4 => '5',
            5 => '6',
            6 => '7',
            7 => '8',
            _ => unreachable!(), // Since rank is guaranteed to be within 0..7
        };

        format!("{}{}", file_char, rank_char)
    }
    #[inline(always)]
    pub const fn get_mask(&self) -> Bitboard {
        Bitboard::new(1u64 << self.0)
    }

    #[inline(always)]
    pub fn from_bitboard(bitboard: Bitboard) -> Vec<Square> {
        bitboard.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic;

    #[test]
    fn test_new() {
        let sq = Square::new(0);
        assert_eq!(sq.get_index(), 0);

        let sq = Square::new(63);
        assert_eq!(sq.get_index(), 63);
    }

    #[test]
    #[should_panic(expected = "Attempted to create square with index more than max of 63")]
    fn test_new_panic() {
        Square::new(64);
    }

    #[test]
    fn test_new_from_file_rank() {
        assert_eq!(Square::new_from_file_rank(0, 0).get_index(), 0);
        assert_eq!(Square::new_from_file_rank(7, 7).get_index(), 63);

        // Catch panic from invalid file
        let result = panic::catch_unwind(|| {
            Square::new_from_file_rank(8, 0);
        });
        assert!(result.is_err());

        // Catch panic from invalid rank
        let result = panic::catch_unwind(|| {
            Square::new_from_file_rank(0, 8);
        });
        assert!(result.is_err());
    }

    #[test]
    fn test_new_from_algebraic_notation() {
        assert_eq!(
            Square::new_from_algebraic_notation("a1")
                .unwrap()
                .get_index(),
            0
        );
        assert_eq!(
            Square::new_from_algebraic_notation("h8")
                .unwrap()
                .get_index(),
            63
        );
        assert_eq!(
            Square::new_from_algebraic_notation("e4")
                .unwrap()
                .to_algebraic_notation(),
            "e4"
        );
        assert!(Square::new_from_algebraic_notation("i9").is_none());
        assert!(Square::new_from_algebraic_notation("a0").is_none());
    }

    #[test]
    fn test_new_from_algebraic_notation_bad_input_is_none() {
        for bad in ["", "e", "e33", "e3 ", "E3", "3e", "é3"] {
            let result = panic::catch_unwind(|| Square::new_from_algebraic_notation(bad));
            assert_eq!(result.ok(), Some(None), "{bad:?} should give None");
        }
    }

    #[test]
    fn test_get_file_rank() {
        let sq = Square::new_from_file_rank(3, 5);
        let (file, rank) = sq.get_file_rank();
        assert_eq!(file, 3);
        assert_eq!(rank, 5);
    }

    #[test]
    fn test_to_algebraic_notation() {
        let sq = Square::new_from_file_rank(0, 0);
        assert_eq!(sq.to_algebraic_notation(), "a1");
        let sq = Square::new_from_file_rank(7, 7);
        assert_eq!(sq.to_algebraic_notation(), "h8");
    }

    #[test]
    fn test_get_mask() {
        let sq = Square::new(0);
        assert_eq!(sq.get_mask(), Bitboard::new(1u64));

        let sq = Square::new(1);
        assert_eq!(sq.get_mask(), Bitboard::new(1u64 << 1));

        let sq = Square::new(63);
        assert_eq!(sq.get_mask(), Bitboard::new(1u64 << 63));
    }

    #[test]
    fn test_get_squares_from_bitboard() {
        let bitboard = (1u64 << 0) | (1u64 << 5) | (1u64 << 63);
        let squares = Square::from_bitboard(Bitboard::new(bitboard));
        let indices: Vec<u8> = squares.iter().map(|s| s.get_index() as u8).collect();
        assert_eq!(indices, vec![0, 5, 63]);
    }
}
