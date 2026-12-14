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
        ((1 as u64) << (self.0 as u64)) as Bitboard
    }

    #[inline(always)]
    pub fn from_bitboard(mut bitboard: Bitboard) -> Vec<Square> {
        let mut squares = Vec::new();
        while bitboard != 0 {
            let idx = bitboard.trailing_zeros() as u8;
            squares.push(Square::new(idx));
            bitboard &= bitboard - 1;
        }
        squares
    }
}
