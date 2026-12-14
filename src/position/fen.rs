//! Reading a position from FEN (Forsyth–Edwards Notation), D7.

use crate::position::{
    board::*,
    castling_rights::{CastlingRights, CastlingSide},
    make_move::en_passant_is_possible,
    zobrist::*,
    Position,
};
use crate::types::geometry::BOARD_SIDE_LENGTH;
use crate::types::*;
use core::str;
use thiserror::Error;

/// The standard starting position.
pub const DEFAULT_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

// This constants used to parse fen string
const FEN_NR_OF_PARTS: usize = 6;
const SPLITTER: char = '/';
const DASH: char = '-';
const SPACE: char = ' ';

// Constants for piece symbols
const WHITE_KING: char = 'K';
const WHITE_QUEEN: char = 'Q';
const WHITE_ROOK: char = 'R';
const WHITE_BISHOP: char = 'B';
const WHITE_KNIGHT: char = 'N';
const WHITE_PAWN: char = 'P';

const BLACK_KING: char = 'k';
const BLACK_QUEEN: char = 'q';
const BLACK_ROOK: char = 'r';
const BLACK_BISHOP: char = 'b';
const BLACK_KNIGHT: char = 'n';
const BLACK_PAWN: char = 'p';

// Side symbols
const WHITE_SIDE: char = 'w';
const BLACK_SIDE: char = 'b';

// Castling sides symbols
const WHITE_KINGSIDE: char = 'K';
const WHITE_QUEENSIDE: char = 'Q';
const BLACK_KINGSIDE: char = 'k';
const BLACK_QUEENSIDE: char = 'q';

// This constants are used only for indexing thru the parts of fen
const BOARD_LAYOUT: usize = 0;
const STARTING_SIDE: usize = 1;
const CASTLING_RIGHTS: usize = 2;
const EN_PASSANT: usize = 3;
const HALF_MOVE_CLOCK: usize = 4;
const FULL_MOVE_COUNTER: usize = 5;

/// Why a FEN string could not be read. Each variant names the field that
/// was wrong; the six space-separated fields are, in order: pieces, side to
/// move, castling rights, en passant square, half-move clock, move number.
#[derive(Error, Debug)]
#[allow(dead_code)]
pub enum FenError {
    /// The string does not have exactly six fields; holds how many it has.
    #[error("FEN stiring given has invalid number of elements of `{0}`, expected 6")]
    InvalidNumOfElements(usize),

    /// The piece layout (field 1) is wrong; holds a description.
    #[error("Error in 1 part of FEN: `{0}` ")]
    PieceLayout(String),
    /// The side to move (field 2) is not `w` or `b`.
    #[error("Error in 2 part of FEN:  Colors")]
    StartingSide,
    /// The castling rights (field 3) are not `-` or letters from `KQkq`.
    #[error("Error in 3 part of FEN:  Castling rights")]
    CastlingRights,
    /// The en passant square (field 4) is not `-` or a square name.
    #[error("Error in 4 part of FEN:  En passant field")]
    EnPassant,
    /// The half-move clock (field 5) is not a number in range.
    #[error("Error in 5 part of FEN: : Half-move clock")]
    HalfMoveClock,
    /// The move number (field 6) is not a number in range.
    #[error("Error in 6 part of FEN:  Full-move number")]
    FullMoveCounte,
}
impl Position {
    /// Parses a FEN string such as [`DEFAULT_FEN`] into a position.
    pub fn from_fen(fen: &str) -> Result<Position, FenError> {
        let separated_fen: Vec<&str> = fen.split(SPACE).collect();
        if separated_fen.len() != FEN_NR_OF_PARTS {
            return Err(FenError::InvalidNumOfElements(separated_fen.len()));
        }

        let board = get_board(separated_fen[BOARD_LAYOUT])?;
        let side_to_move = get_side_to_move(separated_fen[STARTING_SIDE])?;
        let castling_rights = get_castling_rights(separated_fen[CASTLING_RIGHTS])?;
        // Like Stockfish, keep the en passant square only if a pawn can
        // actually capture onto it, so equal positions hash equally.
        let en_passant = get_en_passant(separated_fen[EN_PASSANT], side_to_move)?
            .filter(|&ep| en_passant_is_possible(&board, ep, side_to_move));
        let half_move_clock = get_half_move_clock(separated_fen[HALF_MOVE_CLOCK])?;
        let full_move_count = get_full_move_count(separated_fen[FULL_MOVE_COUNTER])?;

        let mut game = Position::new(
            board,
            side_to_move,
            castling_rights,
            en_passant,
            half_move_clock,
            full_move_count,
            0,
        );
        game.zobrist_key = Zobrist::hash(&game);
        Ok(game)
    }

    /// Writes the position as a FEN string, the reverse of [`Position::from_fen`].
    pub fn to_fen(&self) -> String {
        let mut fen = String::new();

        for rank in (0..BOARD_SIDE_LENGTH as u8).rev() {
            let mut empty = 0;
            for file in 0..BOARD_SIDE_LENGTH as u8 {
                let square = Square::new_from_file_rank(file, rank);
                match self.board.get_piece_at_square(square) {
                    None => empty += 1,
                    Some((piece_type, side)) => {
                        if empty > 0 {
                            fen.push_str(&empty.to_string());
                            empty = 0;
                        }
                        fen.push(piece_char(piece_type, side));
                    }
                }
            }
            if empty > 0 {
                fen.push_str(&empty.to_string());
            }
            if rank > 0 {
                fen.push(SPLITTER);
            }
        }

        fen.push(SPACE);
        fen.push(match self.side_to_move {
            Side::White => WHITE_SIDE,
            Side::Black => BLACK_SIDE,
        });

        fen.push(SPACE);
        let rights = self.castling_rights;
        let castling: String = [
            (rights.can_castle_kingside(Side::White), WHITE_KINGSIDE),
            (rights.can_castle_queenside(Side::White), WHITE_QUEENSIDE),
            (rights.can_castle_kingside(Side::Black), BLACK_KINGSIDE),
            (rights.can_castle_queenside(Side::Black), BLACK_QUEENSIDE),
        ]
        .iter()
        .filter(|(has, _)| *has)
        .map(|(_, ch)| *ch)
        .collect();
        if castling.is_empty() {
            fen.push(DASH);
        } else {
            fen.push_str(&castling);
        }

        fen.push(SPACE);
        match self.en_passant {
            Some(square) => fen.push_str(&square.to_algebraic_notation()),
            None => fen.push(DASH),
        }

        fen.push_str(&format!(
            " {} {}",
            self.half_move_clock, self.full_move_count
        ));
        fen
    }
}

pub(super) fn piece_char(piece_type: PieceType, side: Side) -> char {
    match (piece_type, side) {
        (PieceType::King, Side::White) => WHITE_KING,
        (PieceType::Queen, Side::White) => WHITE_QUEEN,
        (PieceType::Rook, Side::White) => WHITE_ROOK,
        (PieceType::Bishop, Side::White) => WHITE_BISHOP,
        (PieceType::Knight, Side::White) => WHITE_KNIGHT,
        (PieceType::Pawn, Side::White) => WHITE_PAWN,
        (PieceType::King, Side::Black) => BLACK_KING,
        (PieceType::Queen, Side::Black) => BLACK_QUEEN,
        (PieceType::Rook, Side::Black) => BLACK_ROOK,
        (PieceType::Bishop, Side::Black) => BLACK_BISHOP,
        (PieceType::Knight, Side::Black) => BLACK_KNIGHT,
        (PieceType::Pawn, Side::Black) => BLACK_PAWN,
    }
}

fn get_board(s: &str) -> Result<Board, FenError> {
    let fen_ranks: Vec<&str> = s.split(SPLITTER).collect();
    if fen_ranks.len() != 8 {
        return Err(FenError::PieceLayout(format!(
            "The number of board ranks is not equal to 8, ranks number = `{}`",
            fen_ranks.len()
        )));
    }

    let mut board = Board::default();
    for (rank_index, rank) in fen_ranks.iter().enumerate() {
        if rank_index >= BOARD_SIDE_LENGTH {
            return Err(FenError::PieceLayout(format!(
                "Rank index value is more than 8, rank index = `{}`",
                rank_index
            )));
        }

        let mut file_index: u8 = 0;
        for piece in rank.chars() {
            if piece.is_ascii_digit() {
                let empty_squares = piece.to_digit(10).unwrap() as u8;
                if !(1..=8).contains(&empty_squares) {
                    return Err(FenError::PieceLayout(format!(
                        "Invalid number of empty squares: {}, at rank {}, file index {}",
                        empty_squares,
                        rank_index + 1,
                        file_index + 1
                    )));
                }

                file_index += empty_squares;
                continue;
            }
            if file_index >= BOARD_SIDE_LENGTH as u8 {
                return Err(FenError::PieceLayout(format!(
                    "File index value is more than 8, file index = `{}`",
                    file_index
                )));
            }

            let square = Square::new_from_file_rank(file_index, 7 - rank_index as u8);

            match piece {
                WHITE_KING => board.add_piece(square, PieceType::King, Side::White),
                WHITE_QUEEN => board.add_piece(square, PieceType::Queen, Side::White),
                WHITE_ROOK => board.add_piece(square, PieceType::Rook, Side::White),
                WHITE_BISHOP => board.add_piece(square, PieceType::Bishop, Side::White),
                WHITE_KNIGHT => board.add_piece(square, PieceType::Knight, Side::White),
                WHITE_PAWN => board.add_piece(square, PieceType::Pawn, Side::White),

                BLACK_KING => board.add_piece(square, PieceType::King, Side::Black),
                BLACK_QUEEN => board.add_piece(square, PieceType::Queen, Side::Black),
                BLACK_ROOK => board.add_piece(square, PieceType::Rook, Side::Black),
                BLACK_BISHOP => board.add_piece(square, PieceType::Bishop, Side::Black),
                BLACK_KNIGHT => board.add_piece(square, PieceType::Knight, Side::Black),
                BLACK_PAWN => board.add_piece(square, PieceType::Pawn, Side::Black),

                _ => {
                    return Err(FenError::PieceLayout(format!(
                        "Invalid symbol '{}' encountered",
                        piece
                    )))
                }
            }
            // Increment index
            file_index += 1;
        }

        if file_index != BOARD_SIDE_LENGTH as u8 {
            return Err(FenError::PieceLayout(format!(
                "By the end of the rank, file does not have exactly 8 squares, but {}",
                file_index
            )));
        }
    }

    Ok(board)
}
fn get_side_to_move(s: &str) -> Result<Side, FenError> {
    if s.len() != 1 {
        return Err(FenError::StartingSide);
    }

    match s.chars().next() {
        Some(WHITE_SIDE) => Ok(Side::White),
        Some(BLACK_SIDE) => Ok(Side::Black),
        _ => Err(FenError::StartingSide),
    }
}
fn get_castling_rights(s: &str) -> Result<CastlingRights, FenError> {
    let mut cr = CastlingRights::new();
    if s.len() == 1 && s.starts_with(DASH) {
        return Ok(cr);
    }
    if s.is_empty() {
        return Err(FenError::CastlingRights);
    }

    for ch in s.chars() {
        let (side, castling_side) = match ch {
            WHITE_KINGSIDE => (Side::White, CastlingSide::Kingside),
            WHITE_QUEENSIDE => (Side::White, CastlingSide::Queenside),
            BLACK_KINGSIDE => (Side::Black, CastlingSide::Kingside),
            BLACK_QUEENSIDE => (Side::Black, CastlingSide::Queenside),
            _ => return Err(FenError::CastlingRights),
        };
        if cr.has(side, castling_side) {
            return Err(FenError::CastlingRights);
        }
        cr.add(side, castling_side);
    }
    Ok(cr)
}
fn get_en_passant(s: &str, side_to_move: Side) -> Result<Option<Square>, FenError> {
    if s.len() == 1 && s.starts_with(DASH) {
        return Ok(None);
    }
    if s.len() != 2 {
        return Err(FenError::EnPassant);
    }
    let square = Square::new_from_algebraic_notation(s).ok_or(FenError::EnPassant)?;

    // The square is behind the pawn that just moved two squares:
    // rank 6 when White is to move, rank 3 when Black is to move.
    let expected_rank = match side_to_move {
        Side::White => 5,
        Side::Black => 2,
    };
    if square.get_rank() != expected_rank {
        return Err(FenError::EnPassant);
    }
    Ok(Some(square))
}
fn get_half_move_clock(s: &str) -> Result<u8, FenError> {
    match s.parse::<u8>() {
        Ok(x) => Ok(x),
        Err(_) => Err(FenError::HalfMoveClock),
    }
}
fn get_full_move_count(s: &str) -> Result<u16, FenError> {
    match s.parse::<u16>() {
        Ok(x) => Ok(x),
        Err(_) => Err(FenError::FullMoveCounte),
    }
}
