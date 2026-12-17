//! Evaluation: how good a position looks without searching further (D19).
//!
//! Material plus piece-square tables (D36): every piece is worth its value
//! and a bonus or penalty for the square it stands on. The `PieceSquareTables`
//! option turns the tables off, which leaves material only.
//! Scores are in centipawns (a pawn is 100) and always from the side to
//! move's point of view: positive means the side to move is better. That is
//! what negamax needs, and Stockfish and Ethereal return scores the same way.

use crate::position::Position;
use crate::types::{PieceType, Side};

/// A score in centipawns.
pub type Score = i32;

/// Piece values from Tomasz Michniewski's "Simplified Evaluation Function"
/// on the Chess Programming Wiki, whose piece-square tables are below.
/// Bishops are worth a little more than knights. The king has no material
/// value: it is never captured.
pub const PIECE_VALUES: [Score; 6] = [100, 320, 330, 500, 900, 0];

const PIECE_TYPES: [PieceType; 6] = [
    PieceType::Pawn,
    PieceType::Knight,
    PieceType::Bishop,
    PieceType::Rook,
    PieceType::Queen,
    PieceType::King,
];

// Piece-square tables from Tomasz Michniewski's "Simplified Evaluation
// Function", Chess Programming Wiki
// (https://www.chessprogramming.org/Simplified_Evaluation_Function).
//
// Each table is written as the source shows it, as White sees the board:
// the first row is rank 8, the last is rank 1, and each row runs from the
// a-file to the h-file. So for White, the square with index `sq` (a1 = 0,
// h8 = 63; see `types::square`) is at table index `sq ^ 56`: the file stays
// and the rank is flipped (rank 1 is the last row). Black reads the same
// table mirrored top to bottom: Black's square `sq` is at table index `sq`,
// so Black's pawns on rank 7 get what White's get on rank 2.

#[rustfmt::skip]
const PAWN: [Score; 64] = [
      0,   0,   0,   0,   0,   0,   0,   0,
     50,  50,  50,  50,  50,  50,  50,  50,
     10,  10,  20,  30,  30,  20,  10,  10,
      5,   5,  10,  25,  25,  10,   5,   5,
      0,   0,   0,  20,  20,   0,   0,   0,
      5,  -5, -10,   0,   0, -10,  -5,   5,
      5,  10,  10, -20, -20,  10,  10,   5,
      0,   0,   0,   0,   0,   0,   0,   0,
];

#[rustfmt::skip]
const KNIGHT: [Score; 64] = [
    -50, -40, -30, -30, -30, -30, -40, -50,
    -40, -20,   0,   0,   0,   0, -20, -40,
    -30,   0,  10,  15,  15,  10,   0, -30,
    -30,   5,  15,  20,  20,  15,   5, -30,
    -30,   0,  15,  20,  20,  15,   0, -30,
    -30,   5,  10,  15,  15,  10,   5, -30,
    -40, -20,   0,   5,   5,   0, -20, -40,
    -50, -40, -30, -30, -30, -30, -40, -50,
];

#[rustfmt::skip]
const BISHOP: [Score; 64] = [
    -20, -10, -10, -10, -10, -10, -10, -20,
    -10,   0,   0,   0,   0,   0,   0, -10,
    -10,   0,   5,  10,  10,   5,   0, -10,
    -10,   5,   5,  10,  10,   5,   5, -10,
    -10,   0,  10,  10,  10,  10,   0, -10,
    -10,  10,  10,  10,  10,  10,  10, -10,
    -10,   5,   0,   0,   0,   0,   5, -10,
    -20, -10, -10, -10, -10, -10, -10, -20,
];

#[rustfmt::skip]
const ROOK: [Score; 64] = [
      0,   0,   0,   0,   0,   0,   0,   0,
      5,  10,  10,  10,  10,  10,  10,   5,
     -5,   0,   0,   0,   0,   0,   0,  -5,
     -5,   0,   0,   0,   0,   0,   0,  -5,
     -5,   0,   0,   0,   0,   0,   0,  -5,
     -5,   0,   0,   0,   0,   0,   0,  -5,
     -5,   0,   0,   0,   0,   0,   0,  -5,
      0,   0,   0,   5,   5,   0,   0,   0,
];

#[rustfmt::skip]
const QUEEN: [Score; 64] = [
    -20, -10, -10,  -5,  -5, -10, -10, -20,
    -10,   0,   0,   0,   0,   0,   0, -10,
    -10,   0,   5,   5,   5,   5,   0, -10,
     -5,   0,   5,   5,   5,   5,   0,  -5,
      0,   0,   5,   5,   5,   5,   0,  -5,
    -10,   5,   5,   5,   5,   5,   0, -10,
    -10,   0,   5,   0,   0,   0,   0, -10,
    -20, -10, -10,  -5,  -5, -10, -10, -20,
];

#[rustfmt::skip]
const KING_MIDDLEGAME: [Score; 64] = [
    -30, -40, -40, -50, -50, -40, -40, -30,
    -30, -40, -40, -50, -50, -40, -40, -30,
    -30, -40, -40, -50, -50, -40, -40, -30,
    -30, -40, -40, -50, -50, -40, -40, -30,
    -20, -30, -30, -40, -40, -30, -30, -20,
    -10, -20, -20, -20, -20, -20, -20, -10,
     20,  20,   0,   0,   0,   0,  20,  20,
     20,  30,  10,   0,   0,  10,  30,  20,
];

#[rustfmt::skip]
const KING_ENDGAME: [Score; 64] = [
    -50, -40, -30, -20, -20, -30, -40, -50,
    -30, -20, -10,   0,   0, -10, -20, -30,
    -30, -10,  20,  30,  30,  20, -10, -30,
    -30, -10,  30,  40,  40,  30, -10, -30,
    -30, -10,  30,  40,  40,  30, -10, -30,
    -30, -10,  20,  30,  30,  20, -10, -30,
    -30, -30,   0,   0,   0,   0, -30, -30,
    -50, -30, -30, -30, -30, -30, -30, -50,
];

/// The tables by piece type, with the king's middlegame table; the endgame
/// king table is chosen by [`is_endgame`].
const TABLES: [&[Score; 64]; 6] = [&PAWN, &KNIGHT, &BISHOP, &ROOK, &QUEEN, &KING_MIDDLEGAME];

/// The position's score for the side to move. With `piece_square_tables`
/// off (the `PieceSquareTables` option), material only.
pub fn evaluate(pos: &Position, piece_square_tables: bool) -> Score {
    let endgame = piece_square_tables && is_endgame(pos);
    let white = side_score(pos, Side::White, piece_square_tables, endgame);
    let black = side_score(pos, Side::Black, piece_square_tables, endgame);
    match pos.side_to_move {
        Side::White => white - black,
        Side::Black => black - white,
    }
}

/// The endgame rule of the Simplified Evaluation Function: the king uses
/// its endgame table when neither side has a queen, or when every side
/// that has a queen has no rook and at most one minor piece besides it.
fn is_endgame(pos: &Position) -> bool {
    [Side::White, Side::Black].into_iter().all(|side| {
        let count = |pt| pos.board.get_bitboard_of(pt, side).count();
        count(PieceType::Queen) == 0
            || (count(PieceType::Rook) == 0
                && count(PieceType::Knight) + count(PieceType::Bishop) <= 1)
    })
}

/// One side's material, plus its table bonuses when `tables` is set.
fn side_score(pos: &Position, side: Side, tables: bool, endgame: bool) -> Score {
    let mut total = 0;
    for &pt in &PIECE_TYPES {
        let mut pieces = pos.board.get_bitboard_of(pt, side);
        total += pieces.count() as Score * PIECE_VALUES[pt as usize];
        if !tables {
            continue;
        }
        let table = if pt == PieceType::King && endgame {
            &KING_ENDGAME
        } else {
            TABLES[pt as usize]
        };
        while let Some(square) = pieces.pop_lsb() {
            let index = match side {
                Side::White => square.get_index() ^ 56,
                Side::Black => square.get_index(),
            };
            total += table[index];
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(fen: &str) -> Score {
        evaluate(&Position::from_fen(fen).unwrap(), false)
    }

    fn eval_with_tables(fen: &str) -> Score {
        evaluate(&Position::from_fen(fen).unwrap(), true)
    }

    #[test]
    fn start_position_is_level() {
        assert_eq!(eval(crate::position::DEFAULT_FEN), 0);
        assert_eq!(eval_with_tables(crate::position::DEFAULT_FEN), 0);
    }

    #[test]
    fn score_is_from_the_side_to_moves_view() {
        // White is a queen up.
        assert_eq!(eval("4k3/8/8/8/8/8/8/3QK3 w - - 0 1"), 900);
        assert_eq!(eval("4k3/8/8/8/8/8/8/3QK3 b - - 0 1"), -900);
    }

    #[test]
    fn every_piece_type_counts() {
        // White: pawn, knight, bishop, rook, queen. Black: a lone king.
        assert_eq!(eval("4k3/8/8/8/8/8/P7/NBRQK3 w - - 0 1"), 2150);
    }

    /// The same position with the colours swapped and the board flipped
    /// top to bottom: pieces change colour and rank, the side to move and
    /// the castling rights swap sides, the en passant square changes rank.
    fn flipped_fen(fen: &str) -> String {
        let mut fields = fen.split_whitespace();
        let board = fields.next().unwrap();
        let side = fields.next().unwrap();
        let castling = fields.next().unwrap();
        let en_passant = fields.next().unwrap();
        let rest: Vec<&str> = fields.collect();
        let swap_case = |c: char| {
            if c.is_ascii_uppercase() {
                c.to_ascii_lowercase()
            } else {
                c.to_ascii_uppercase()
            }
        };
        let board: Vec<String> = board
            .split('/')
            .rev()
            .map(|rank| rank.chars().map(swap_case).collect())
            .collect();
        let side = if side == "w" { "b" } else { "w" };
        let castling: String = if castling == "-" {
            "-".to_string()
        } else {
            castling.chars().map(swap_case).collect()
        };
        let en_passant = match en_passant {
            "-" => "-".to_string(),
            square => {
                let (file, rank) = square.split_at(1);
                format!("{file}{}", 9 - rank.parse::<u8>().unwrap())
            }
        };
        format!(
            "{} {side} {castling} {en_passant} {}",
            board.join("/"),
            rest.join(" ")
        )
    }

    #[test]
    fn flipped_fen_of_the_start_position() {
        assert_eq!(
            flipped_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b Kq e3 0 1"),
            "rnbqkbnr/pppp1ppp/8/4p3/8/8/PPPPPPPP/RNBQKBNR w kQ e6 0 1"
        );
    }

    /// Positions to flip: every bench position, the perft positions and
    /// some endgames.
    fn flip_test_positions() -> Vec<String> {
        let mut fens: Vec<String> = crate::uci::bench::POSITIONS
            .iter()
            .map(|fen| {
                let fen = fen.split(" moves").next().unwrap();
                // Some bench FENs leave out the move counters.
                match fen.split_whitespace().count() {
                    4 => format!("{fen} 0 1"),
                    _ => fen.to_string(),
                }
            })
            .collect();
        fens.extend(
            [
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
                "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
                "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                // Endgames, with en passant, a queen with one minor piece
                // (the king's endgame table) and with a rook (middlegame).
                "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
                "4k3/8/8/8/8/8/3q4/4K1N1 b - - 0 1",
                "4k3/8/8/8/8/8/3q1r2/4K1N1 b - - 0 1",
                "4k3/pppp4/8/8/8/8/4PPPP/4K3 w - - 0 1",
                "8/5k2/8/8/2P5/8/2K5/3B4 b - - 0 1",
            ]
            .map(String::from),
        );
        fens
    }

    #[test]
    fn evaluation_is_the_same_on_the_flipped_board() {
        for fen in flip_test_positions() {
            let flipped = flipped_fen(&fen);
            for tables in [false, true] {
                assert_eq!(
                    evaluate(&Position::from_fen(&fen).unwrap(), tables),
                    evaluate(&Position::from_fen(&flipped).unwrap(), tables),
                    "{fen} against {flipped}, tables {tables}"
                );
            }
        }
    }

    #[test]
    fn a_knight_on_e4_beats_a_knight_on_a1() {
        let centre = eval_with_tables("4k3/8/8/8/4N3/8/8/4K3 w - - 0 1");
        let corner = eval_with_tables("4k3/8/8/8/8/8/8/N3K3 w - - 0 1");
        // +20 on e4 against -50 on a1, with the same material.
        assert_eq!(centre - corner, 70);
        // Black's knights read the table mirrored: e5 is Black's e4.
        assert_eq!(eval_with_tables("4k3/8/8/4n3/8/8/8/4K3 b - - 0 1"), centre);
    }

    #[test]
    fn a_central_pawn_push_improves_the_score() {
        // Both kings are on their first rank, so their tables cancel.
        // The pawn on e2 is worth 100 - 20, on e4 100 + 20.
        let before = eval_with_tables("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1");
        let after = eval_with_tables("4k3/8/8/8/4P3/8/8/4K3 b - - 0 1");
        assert_eq!(before, 80);
        // After the push it is Black's turn, so the score is negated.
        assert_eq!(-after, 120);
    }

    /// The table bonuses alone: the evaluation with the tables on minus
    /// the material-only evaluation.
    fn bonus(fen: &str) -> Score {
        let pos = Position::from_fen(fen).unwrap();
        evaluate(&pos, true) - evaluate(&pos, false)
    }

    #[test]
    fn the_king_table_switches_to_the_endgame_one_by_the_rule() {
        // White king on e4 (table index 36), Black king on e8 (index 60).
        // No queens: the endgame table, e4 +40 against e8 -30.
        assert_eq!(bonus("4k3/8/8/8/4K3/8/8/8 w - - 0 1"), 40 + 30);
        // A queen and a rook each: the middlegame table, e4 -40, e8 0.
        // The queens on d1 and d8 and the rooks on a1 and a8 get 0, and
        // the rook on a1 and the queens' squares are the same for both.
        assert_eq!(bonus("r2qk3/8/8/8/4K3/8/8/R2Q4 w - - 0 1"), -40);
        // A queen and one minor piece each, no rooks: the endgame table.
        // White: king +40, queen d1 -5, bishop c1 -10. Black: king -30,
        // queen d8 -5, knight g8 -40... as the tables read for Black.
        let fen = "3qk1n1/8/8/8/4K3/8/8/2BQ4 w - - 0 1";
        let white = KING_ENDGAME[36] + QUEEN[3 ^ 56] + BISHOP[2 ^ 56];
        let black = KING_ENDGAME[60] + QUEEN[59] + KNIGHT[62];
        assert_eq!(bonus(fen), white - black);
    }

    #[test]
    fn the_rule_for_the_endgame_king_table() {
        let endgame = |fen: &str| is_endgame(&Position::from_fen(fen).unwrap());
        assert!(endgame("4k3/8/8/8/8/8/8/4K3 w - - 0 1"));
        assert!(endgame("4k3/pp6/8/8/8/8/PPP5/RNB1K2R w - - 0 1")); // no queens
        assert!(endgame("4k3/8/8/8/8/8/8/3QK3 w - - 0 1")); // a lone queen
        assert!(endgame("4k3/8/8/8/8/8/8/2NQK3 w - - 0 1")); // queen and a minor
        assert!(!endgame("4k3/8/8/8/8/8/8/1NBQK3 w - - 0 1")); // two minors
        assert!(!endgame("4k3/8/8/8/8/8/8/R2QK3 w - - 0 1")); // queen and rook
                                                              // Both sides need to qualify.
        assert!(endgame("3qk3/8/8/8/8/8/8/2NQK3 w - - 0 1")); // both qualify
        assert!(!endgame("1nbqk3/8/8/8/8/8/8/3QK3 w - - 0 1")); // Black: two minors
        assert!(!endgame("r2qk3/8/8/8/8/8/8/3QK3 w - - 0 1")); // Black: queen and rook
    }

    #[test]
    fn with_the_tables_off_the_evaluation_is_material_only() {
        for fen in flip_test_positions() {
            let pos = Position::from_fen(&fen).unwrap();
            let count = |side| -> Score {
                PIECE_TYPES
                    .iter()
                    .map(|&pt| {
                        pos.board.get_bitboard_of(pt, side).count() as Score
                            * PIECE_VALUES[pt as usize]
                    })
                    .sum()
            };
            let (white, black) = (count(Side::White), count(Side::Black));
            let expected = match pos.side_to_move {
                Side::White => white - black,
                Side::Black => black - white,
            };
            assert_eq!(evaluate(&pos, false), expected, "{fen}");
        }
    }
}
