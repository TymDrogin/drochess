//! Move generation: every move the side to move can play.
//!
//! Generation happens in two steps (D11, D15):
//!
//! 1. [`pseudo_legal_moves`] lists every move that follows the pieces'
//!    movement rules, even one that leaves our own king in check. Most of the
//!    work is bitboard operations: a piece's attack set, minus our own pieces,
//!    is its list of target squares.
//! 2. [`legal_moves`] plays each of them on a copy of the position and keeps
//!    the ones after which our king is not attacked ([`is_square_attacked`]).
//!    The search skips the list and calls [`make_move_if_legal`] on each move as it
//!    reaches it, so moves a cutoff skips are never checked.
//!
//! Quiescence search needs only the captures and queen promotions, so
//! [`pseudo_legal_captures`] generates just those, without the quiet moves.
//!
//! This "generate, then filter" approach is simple and hard to get wrong. Top
//! engines such as Stockfish generate legal moves directly using pins, which
//! is faster but has many more special cases. [`perft`] checks the result
//! against known move counts.
//! See <https://www.chessprogramming.org/Move_Generation>.

pub mod constants;
mod list;
mod perft;

pub use list::{MAX_MOVES, MoveList, ScoredMove};

pub use perft::{perft, perft_divide};

use crate::position::Position;
use crate::types::attacks::*;
use crate::types::geometry::*;
use crate::types::sliders::*;
use crate::types::*;
use constants::*;

// Move generation is a set of plain functions (D15). `pseudo_legal_moves` returns
// pseudo-legal moves: every move that follows the pieces' movement rules,
// including ones that leave our own king in check. The legality filter comes
// on top (D11).

const QUIET_PROMOTIONS: [MoveFlags; 4] = [
    MoveFlags::QueenPromotion,
    MoveFlags::RookPromotion,
    MoveFlags::BishopPromotion,
    MoveFlags::KnightPromotion,
];
const CAPTURE_PROMOTIONS: [MoveFlags; 4] = [
    MoveFlags::QueenPromoCapture,
    MoveFlags::RookPromoCapture,
    MoveFlags::BishopPromoCapture,
    MoveFlags::KnightPromoCapture,
];

/// Every pseudo-legal move for the side to move.
pub fn pseudo_legal_moves(pos: &Position) -> MoveList {
    let mut moves = MoveList::new();
    let masks = Masks::new(pos);

    pawn_moves(pos, &masks, &mut moves);
    knight_moves(pos, &masks, &mut moves);
    bishop_moves(pos, &masks, &mut moves);
    rook_moves(pos, &masks, &mut moves);
    queen_moves(pos, &masks, &mut moves);
    king_moves(pos, &masks, &mut moves);
    castling_moves(pos, &masks, &mut moves);
    moves
}

/// The pseudo-legal moves quiescence search plays (D35): every capture (en
/// passant and capturing promotions included) and every promotion to a
/// queen. The same moves, in the same order, as filtering
/// [`pseudo_legal_moves`] with [`Move::is_capture_or_queen_promotion`], but
/// without generating the quiet moves first.
pub fn pseudo_legal_captures(pos: &Position) -> MoveList {
    let mut moves = MoveList::new();
    let mut masks = Masks::new(pos);
    // The pieces may only move onto enemy pieces.
    masks.targets = masks.enemies;

    pawn_captures(pos, &masks, &mut moves);
    knight_moves(pos, &masks, &mut moves);
    bishop_moves(pos, &masks, &mut moves);
    rook_moves(pos, &masks, &mut moves);
    queen_moves(pos, &masks, &mut moves);
    king_moves(pos, &masks, &mut moves);
    moves
}

/// Checks that [`pseudo_legal_captures`] gives exactly the filtered
/// [`pseudo_legal_moves`] in `pos` and every position up to `depth` legal
/// moves below it.
#[cfg(test)]
pub(crate) fn assert_captures_match_filtering(pos: &Position, depth: u8) {
    let mut filtered = pseudo_legal_moves(pos);
    filtered.retain(|m| m.is_capture_or_queen_promotion());
    assert_eq!(pseudo_legal_captures(pos), filtered, "{}", pos.to_fen());
    if depth > 0 {
        for m in legal_moves(pos) {
            assert_captures_match_filtering(&pos.make_move(m), depth - 1);
        }
    }
}

/// Every legal move for the side to move (D11): the pseudo-legal moves that
/// don't leave our own king attacked. Each one is played on a copy of the
/// position to check, by [`make_move_if_legal`]. Castling is already fully checked
/// when generated.
pub fn legal_moves(pos: &Position) -> Vec<Move> {
    let mut scratch = *pos;
    pseudo_legal_moves(pos)
        .iter()
        .filter(|&m| make_move_if_legal_into(pos, m, &mut scratch))
        .collect()
}

/// Plays the pseudo-legal move `m` on a copy of `pos` and returns the result,
/// or `None` when it leaves our own king attacked (the move is illegal). The
/// one legality test, shared by [`legal_moves`] and the search, which uses it
/// to check a move only when it reaches it.
pub fn make_move_if_legal(pos: &Position, m: Move) -> Option<Position> {
    let mut after = *pos;
    make_move_if_legal_into(pos, m, &mut after).then_some(after)
}

/// Like [`make_move_if_legal`], but writes the result into `out` (one copy
/// of the position per move, not several). Returns whether `m` is legal;
/// when it isn't, `out` holds the illegal position and must not be used.
pub fn make_move_if_legal_into(pos: &Position, m: Move, out: &mut Position) -> bool {
    let us = pos.side_to_move;
    pos.make_move_into(m, out);
    // A board without a king has nothing to leave in check.
    match out.board.get_bitboard_of(PieceType::King, us).lsb() {
        Some(king) => !is_square_attacked(out, king, us.opposite()),
        None => true,
    }
}

/// Whether the side to move's king is attacked. A board without a king
/// (only possible from a hand-made FEN) is never in check.
pub fn is_in_check(pos: &Position) -> bool {
    let us = pos.side_to_move;
    pos.board
        .get_bitboard_of(PieceType::King, us)
        .lsb()
        .is_some_and(|king| is_square_attacked(pos, king, us.opposite()))
}

/// Occupancy masks every piece's generator needs, worked out once per call.
struct Masks {
    /// Every occupied square.
    occupancy: Bitboard,
    /// Squares holding an enemy piece.
    enemies: Bitboard,
    /// Squares a piece may move to: empty or holding an enemy piece.
    targets: Bitboard,
}

impl Masks {
    fn new(pos: &Position) -> Self {
        let us = pos.side_to_move as usize;
        let them = pos.side_to_move.opposite() as usize;
        Self {
            occupancy: pos.board.occupancy[us] | pos.board.occupancy[them],
            enemies: pos.board.occupancy[them],
            targets: !pos.board.occupancy[us],
        }
    }
}

// One generator per piece type, in the order Pawn, Knight, Bishop, Rook,
// Queen, King. Each is inlined into `pseudo_legal_moves`, so splitting them
// up costs nothing at runtime.

#[inline(always)]
fn knight_moves(pos: &Position, masks: &Masks, moves: &mut MoveList) {
    for from in pos
        .board
        .get_bitboard_of(PieceType::Knight, pos.side_to_move)
    {
        let attacks = KNIGHT_ATTACKS[from.get_index()];
        push_piece_moves(from, attacks & masks.targets, masks.enemies, moves);
    }
}

#[inline(always)]
fn bishop_moves(pos: &Position, masks: &Masks, moves: &mut MoveList) {
    for from in pos
        .board
        .get_bitboard_of(PieceType::Bishop, pos.side_to_move)
    {
        let attacks = bishop_attacks(from, masks.occupancy);
        push_piece_moves(from, attacks & masks.targets, masks.enemies, moves);
    }
}

#[inline(always)]
fn rook_moves(pos: &Position, masks: &Masks, moves: &mut MoveList) {
    for from in pos.board.get_bitboard_of(PieceType::Rook, pos.side_to_move) {
        let attacks = rook_attacks(from, masks.occupancy);
        push_piece_moves(from, attacks & masks.targets, masks.enemies, moves);
    }
}

#[inline(always)]
fn queen_moves(pos: &Position, masks: &Masks, moves: &mut MoveList) {
    for from in pos
        .board
        .get_bitboard_of(PieceType::Queen, pos.side_to_move)
    {
        let attacks = queen_attacks(from, masks.occupancy);
        push_piece_moves(from, attacks & masks.targets, masks.enemies, moves);
    }
}

/// King steps, without castling. Looping over the king bitboard, instead of
/// taking its one square, means a board without a king gives no king moves
/// rather than a panic.
#[inline(always)]
fn king_moves(pos: &Position, masks: &Masks, moves: &mut MoveList) {
    for from in pos.board.get_bitboard_of(PieceType::King, pos.side_to_move) {
        let attacks = KING_ATTACKS[from.get_index()];
        push_piece_moves(from, attacks & masks.targets, masks.enemies, moves);
    }
}

/// Adds a move from `from` to each square in `destinations`, flagged as a
/// capture when an enemy piece stands there.
fn push_piece_moves(from: Square, destinations: Bitboard, enemies: Bitboard, moves: &mut MoveList) {
    for to in destinations {
        let flags = if enemies.contains(to) {
            MoveFlags::Capture
        } else {
            MoveFlags::Quiet
        };
        moves.push(Move::encode(from, to, flags));
    }
}

/// Pawn moves, found for all pawns at once by shifting the pawn bitboard, as
/// Stockfish and Ethereal do. Each target square then gives back its origin
/// by shifting the other way.
#[inline(always)]
fn pawn_moves(pos: &Position, masks: &Masks, moves: &mut MoveList) {
    let us = pos.side_to_move;
    let pawns = pos.board.get_bitboard_of(PieceType::Pawn, us).as_u64();
    let empty = !masks.occupancy.as_u64();

    // Directions and ranks seen from the side to move.
    let (up, up_left, up_right, double_push_rank, promotion_rank) = match us {
        Side::White => (NORTH, NORTHWEST, NORTHEAST, RANK_3, RANK_8),
        Side::Black => (SOUTH, SOUTHWEST, SOUTHEAST, RANK_6, RANK_1),
    };

    // Pushes. A double push is a single push that lands on the third rank
    // (from our side) and can go one square further.
    let single = shift(pawns, up) & empty;
    let double = shift(single & double_push_rank, up) & empty;
    push_pawn_moves(single & !promotion_rank, up, MoveFlags::Quiet, moves);
    push_pawn_moves(double, 2 * up, MoveFlags::DoublePawnPush, moves);
    push_promotions(single & promotion_rank, up, &QUIET_PROMOTIONS, moves);

    // Captures. Masking out the far file stops a capture from wrapping
    // around the board edge.
    let enemies = masks.enemies.as_u64();
    for (dir, keep) in [(up_left, NOT_H_FILE), (up_right, NOT_A_FILE)] {
        let captures = shift(pawns, dir) & keep & enemies;
        push_pawn_moves(captures & !promotion_rank, dir, MoveFlags::Capture, moves);
        push_promotions(captures & promotion_rank, dir, &CAPTURE_PROMOTIONS, moves);
    }

    // En passant. The pawns that can capture onto the square are those an
    // enemy pawn standing on it would attack: the same reverse lookup that
    // Stockfish uses.
    if let Some(ep) = pos.en_passant {
        let attackers = PAWN_ATTACKS[us.opposite() as usize][ep.get_index()] & Bitboard::new(pawns);
        for from in attackers {
            moves.push(Move::encode(from, ep, MoveFlags::EpCapture));
        }
    }
}

/// The pawn moves of [`pawn_moves`] that [`pseudo_legal_captures`] wants, in
/// the same order: pushes to the last rank as queen promotions only, then
/// the captures, then en passant.
#[inline(always)]
fn pawn_captures(pos: &Position, masks: &Masks, moves: &mut MoveList) {
    let us = pos.side_to_move;
    let pawns = pos.board.get_bitboard_of(PieceType::Pawn, us).as_u64();
    let empty = !masks.occupancy.as_u64();
    let (up, up_left, up_right, promotion_rank) = match us {
        Side::White => (NORTH, NORTHWEST, NORTHEAST, RANK_8),
        Side::Black => (SOUTH, SOUTHWEST, SOUTHEAST, RANK_1),
    };

    let promoting = shift(pawns, up) & empty & promotion_rank;
    push_pawn_moves(promoting, up, MoveFlags::QueenPromotion, moves);

    let enemies = masks.enemies.as_u64();
    for (dir, keep) in [(up_left, NOT_H_FILE), (up_right, NOT_A_FILE)] {
        let captures = shift(pawns, dir) & keep & enemies;
        push_pawn_moves(captures & !promotion_rank, dir, MoveFlags::Capture, moves);
        push_promotions(captures & promotion_rank, dir, &CAPTURE_PROMOTIONS, moves);
    }

    if let Some(ep) = pos.en_passant {
        let attackers = PAWN_ATTACKS[us.opposite() as usize][ep.get_index()] & Bitboard::new(pawns);
        for from in attackers {
            moves.push(Move::encode(from, ep, MoveFlags::EpCapture));
        }
    }
}

/// Adds a pawn move to each square in `destinations`, coming from `dir` back.
fn push_pawn_moves(destinations: u64, dir: i32, flags: MoveFlags, moves: &mut MoveList) {
    for to in Bitboard::new(destinations) {
        moves.push(Move::encode(from_square(to, dir), to, flags));
    }
}

/// Adds the four promotions to each square in `destinations`.
fn push_promotions(destinations: u64, dir: i32, flags: &[MoveFlags; 4], moves: &mut MoveList) {
    for to in Bitboard::new(destinations) {
        let from = from_square(to, dir);
        for &flag in flags {
            moves.push(Move::encode(from, to, flag));
        }
    }
}

#[inline(always)]
fn from_square(to: Square, dir: i32) -> Square {
    Square::new((to.get_index() as i32 - dir) as u8)
}

/// Castling, with every rule except one: our rights, the squares between king
/// and rook empty, our rook in its corner, and the king neither in check nor
/// passing through or landing on an attacked square. The rook may pass an
/// attacked square (b1 or b8).
///
/// Ethereal also checks the landing square here, although the legality
/// filter would catch it, so castling moves are fully legal on their own.
#[inline(always)]
fn castling_moves(pos: &Position, masks: &Masks, moves: &mut MoveList) {
    let us = pos.side_to_move;
    let them = us.opposite();
    let side = us as usize;
    let rights = pos.castling_rights;
    let rooks = pos.board.get_bitboard_of(PieceType::Rook, us);
    let king_start = Square::new(CASTLING_KING_START_INDEX[side]);

    // The king walks from its start to its end square, one file at a time.
    // None of those squares may be attacked.
    let path_is_safe = |end: u8| {
        let (low, high) = (
            king_start.get_index().min(end as usize),
            king_start.get_index().max(end as usize),
        );
        (low..=high).all(|i| !is_square_attacked(pos, Square::new(i as u8), them))
    };

    if rights.has_kingside(us)
        && (CASTLING_KINGSIDE_OCCUPANCY_MASK[side] & masks.occupancy).is_empty()
        && rooks.contains(Square::new(CASTLING_ROOK_KINGSIDE_START_INDEX[side]))
        && path_is_safe(CASTLING_KING_KINGSIDE_END_INDEX[side])
    {
        let king_end = Square::new(CASTLING_KING_KINGSIDE_END_INDEX[side]);
        moves.push(Move::encode(king_start, king_end, MoveFlags::KingCastle));
    }
    if rights.has_queenside(us)
        && (CASTLING_QUEENSIDE_OCCUPANCY_MASK[side] & masks.occupancy).is_empty()
        && rooks.contains(Square::new(CASTLING_ROOK_QUEENSIDE_START_INDEX[side]))
        && path_is_safe(CASTLING_KING_QUEENSIDE_END_INDEX[side])
    {
        let king_end = Square::new(CASTLING_KING_QUEENSIDE_END_INDEX[side]);
        moves.push(Move::encode(king_start, king_end, MoveFlags::QueenCastle));
    }
}

/// Whether any piece of side `by` attacks `square`.
///
/// Instead of generating `by`'s moves and looking for one that lands on
/// `square`, this works backwards. Attacks are symmetric: if a knight on
/// `square` could jump to f3, then a knight on f3 can jump to `square`. So we
/// pretend a piece of each kind stands on `square`, take its attack set, and
/// check whether it hits a real enemy piece of that same kind:
///
/// - knight and king: their attack tables from `square`
/// - bishop and rook: their ray attacks from `square` over the real board,
///   so a piece in between blocks the ray just as in a game. Queens move
///   like both, so they are counted on both kinds of ray.
/// - pawn: the one piece whose attacks are not symmetric, since pawns only
///   capture forwards. A pawn of the *defending* colour on `square` attacks
///   exactly the squares an attacking pawn would capture onto `square` from.
///
/// Stockfish's `attackers_to` uses the same idea. It costs at most a handful
/// of table lookups and two ray walks, and stops at the first attacker found.
pub fn is_square_attacked(pos: &Position, square: Square, by: Side) -> bool {
    let board = &pos.board;
    let defender = by.opposite() as usize;
    let index = square.get_index();
    let occupancy = board.occupancy[0] | board.occupancy[1];
    let queens = board.get_bitboard_of(PieceType::Queen, by);

    (PAWN_ATTACKS[defender][index] & board.get_bitboard_of(PieceType::Pawn, by)).is_not_empty()
        || (KNIGHT_ATTACKS[index] & board.get_bitboard_of(PieceType::Knight, by)).is_not_empty()
        || (KING_ATTACKS[index] & board.get_bitboard_of(PieceType::King, by)).is_not_empty()
        || (bishop_attacks(square, occupancy)
            & (board.get_bitboard_of(PieceType::Bishop, by) | queens))
            .is_not_empty()
        || (rook_attacks(square, occupancy) & (board.get_bitboard_of(PieceType::Rook, by) | queens))
            .is_not_empty()
}

/// All pieces of side `by` that attack `square`, found the same backwards
/// way as [`is_square_attacked`] but collecting every attacker instead of
/// stopping at the first. Used to list the pieces giving check (`d`).
pub fn attackers_to(pos: &Position, square: Square, by: Side) -> Bitboard {
    let board = &pos.board;
    let defender = by.opposite() as usize;
    let index = square.get_index();
    let occupancy = board.occupancy[0] | board.occupancy[1];
    let queens = board.get_bitboard_of(PieceType::Queen, by);

    (PAWN_ATTACKS[defender][index] & board.get_bitboard_of(PieceType::Pawn, by))
        | (KNIGHT_ATTACKS[index] & board.get_bitboard_of(PieceType::Knight, by))
        | (KING_ATTACKS[index] & board.get_bitboard_of(PieceType::King, by))
        | (bishop_attacks(square, occupancy)
            & (board.get_bitboard_of(PieceType::Bishop, by) | queens))
        | (rook_attacks(square, occupancy) & (board.get_bitboard_of(PieceType::Rook, by) | queens))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::DEFAULT_FEN;

    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

    fn moves_of(fen: &str) -> Vec<Move> {
        pseudo_legal_moves(&Position::from_fen(fen).unwrap()).to_vec()
    }

    fn sq(name: &str) -> Square {
        Square::new_from_algebraic_notation(name).unwrap()
    }

    fn mv(from: &str, to: &str, flags: MoveFlags) -> Move {
        Move::encode(sq(from), sq(to), flags)
    }

    /// The moves that start on `from`.
    fn moves_from(moves: &[Move], from: &str) -> Vec<Move> {
        moves
            .iter()
            .copied()
            .filter(|m| m.get_from_square() == sq(from))
            .collect()
    }

    #[test]
    fn start_position_has_20_moves() {
        assert_eq!(moves_of(DEFAULT_FEN).len(), 20);
    }

    #[test]
    fn kiwipete_has_48_moves() {
        // Every pseudo-legal move in Kiwipete is also legal, so this matches
        // the published perft(1) of 48.
        assert_eq!(moves_of(KIWIPETE).len(), 48);
    }

    #[test]
    fn moves_never_land_on_own_pieces_and_captures_are_flagged() {
        for fen in [DEFAULT_FEN, KIWIPETE] {
            let pos = Position::from_fen(fen).unwrap();
            let own = pos.board.occupancy[pos.side_to_move as usize];
            let enemies = pos.board.occupancy[pos.side_to_move.opposite() as usize];
            for m in pseudo_legal_moves(&pos).iter() {
                let to = m.get_to_square();
                assert!(!own.contains(to), "{m} lands on its own piece");
                if !m.is_ep_capture() {
                    assert_eq!(m.is_capture(), enemies.contains(to), "{m}");
                }
            }
        }
    }

    #[test]
    fn pawn_pushes_stop_at_blockers() {
        // e2 is blocked on e3: no pushes. d2 is blocked on d4: one push only.
        let moves = moves_of("4k3/8/8/8/3n4/4n3/3PP3/7K w - - 0 1");
        assert!(moves_from(&moves, "e2").is_empty());
        assert_eq!(
            moves_from(&moves, "d2"),
            vec![
                mv("d2", "d3", MoveFlags::Quiet),
                mv("d2", "e3", MoveFlags::Capture)
            ]
        );
    }

    #[test]
    fn double_pushes_for_both_sides() {
        let white = moves_of("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1");
        assert!(white.contains(&mv("e2", "e4", MoveFlags::DoublePawnPush)));
        let black = moves_of("4k3/4p3/8/8/8/8/8/4K3 b - - 0 1");
        assert!(black.contains(&mv("e7", "e5", MoveFlags::DoublePawnPush)));
    }

    #[test]
    fn white_pawn_promotes_to_all_four_pieces_by_push_and_capture() {
        let moves = moves_of("n1n1k3/1P6/8/8/8/8/8/4K3 w - - 0 1");
        let mut pawn_moves = moves_from(&moves, "b7");
        pawn_moves.sort_by_key(|m| format!("{m}"));
        let mut expected = Vec::new();
        for to in ["a8", "c8"] {
            for flags in CAPTURE_PROMOTIONS {
                expected.push(mv("b7", to, flags));
            }
        }
        for flags in QUIET_PROMOTIONS {
            expected.push(mv("b7", "b8", flags));
        }
        expected.sort_by_key(|m| format!("{m}"));
        assert_eq!(pawn_moves, expected);
    }

    #[test]
    fn black_pawn_promotes_to_all_four_pieces() {
        let moves = moves_of("4k3/8/8/8/8/8/6p1/K6R b - - 0 1");
        let pawn_moves = moves_from(&moves, "g2");
        assert_eq!(pawn_moves.len(), 8);
        assert!(pawn_moves.contains(&mv("g2", "g1", MoveFlags::KnightPromotion)));
        assert!(pawn_moves.contains(&mv("g2", "h1", MoveFlags::QueenPromoCapture)));
    }

    #[test]
    fn pawn_captures_do_not_wrap_around_the_board() {
        // A pawn on a2 must not "capture" h4 (one rank up on the other side).
        let moves = moves_of("4k3/8/8/8/8/7n/P7/4K3 w - - 0 1");
        assert_eq!(
            moves_from(&moves, "a2"),
            vec![
                mv("a2", "a3", MoveFlags::Quiet),
                mv("a2", "a4", MoveFlags::DoublePawnPush)
            ]
        );
    }

    #[test]
    fn en_passant_from_both_neighbours() {
        let moves = moves_of("4k3/8/8/2PpP3/8/8/8/4K3 w - d6 0 1");
        assert!(moves.contains(&mv("c5", "d6", MoveFlags::EpCapture)));
        assert!(moves.contains(&mv("e5", "d6", MoveFlags::EpCapture)));
    }

    #[test]
    fn en_passant_for_black() {
        let moves = moves_of("4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1");
        assert!(moves.contains(&mv("d4", "e3", MoveFlags::EpCapture)));
    }

    #[test]
    fn no_en_passant_without_a_square() {
        let moves = moves_of("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 1");
        assert!(!moves.iter().any(|m| m.is_ep_capture()));
    }

    #[test]
    fn sliders_and_leapers() {
        // Rook a1 sees the a-file up to the enemy on a8, and b1..h1 is free
        // apart from the knight on g1 (own piece). Knight g1: e2, f3, h3.
        let moves = moves_of("r3k3/8/8/8/8/8/8/R3K1N1 w - - 0 1");
        assert_eq!(moves_from(&moves, "a1").len(), 7 + 3);
        assert!(moves.contains(&mv("a1", "a8", MoveFlags::Capture)));
        assert_eq!(moves_from(&moves, "g1").len(), 3);
    }

    #[test]
    fn board_without_a_king_does_not_panic() {
        let moves = moves_of("4k3/8/8/8/8/8/8/R7 w - - 0 1");
        assert_eq!(moves.len(), 14);
    }

    fn attacked(fen: &str, square: &str, by: Side) -> bool {
        is_square_attacked(&Position::from_fen(fen).unwrap(), sq(square), by)
    }

    #[test]
    fn pawns_attack_diagonally_forwards_only() {
        let fen = "4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1";
        // White pawn e4 attacks d5 and f5, not e5 or the squares behind it.
        assert!(attacked(fen, "d5", Side::White));
        assert!(attacked(fen, "f5", Side::White));
        assert!(!attacked(fen, "e5", Side::White));
        assert!(!attacked(fen, "d3", Side::White));
        // Black pawn d5 attacks c4 and e4, not d4 or c6.
        assert!(attacked(fen, "e4", Side::Black));
        assert!(attacked(fen, "c4", Side::Black));
        assert!(!attacked(fen, "d4", Side::Black));
        assert!(!attacked(fen, "c6", Side::Black));
    }

    #[test]
    fn knights_and_kings_attack_their_patterns() {
        let fen = "4k3/8/8/8/8/8/8/4K1N1 w - - 0 1";
        assert!(attacked(fen, "f3", Side::White));
        assert!(attacked(fen, "h3", Side::White));
        assert!(!attacked(fen, "g3", Side::White));
        assert!(attacked(fen, "d2", Side::White));
        assert!(attacked(fen, "d7", Side::Black));
        assert!(!attacked(fen, "e6", Side::Black));
    }

    #[test]
    fn sliders_are_blocked_by_any_piece() {
        // Bishop a1 is blocked by the Black pawn on c3; rook h8 by the knight on h4.
        let fen = "4k2r/8/8/8/7n/2p5/8/B3K3 w - - 0 1";
        assert!(attacked(fen, "b2", Side::White));
        assert!(attacked(fen, "c3", Side::White));
        assert!(!attacked(fen, "d4", Side::White));
        assert!(attacked(fen, "h5", Side::Black));
        assert!(attacked(fen, "h4", Side::Black));
        assert!(!attacked(fen, "h3", Side::Black));
    }

    #[test]
    fn queens_attack_along_lines_and_diagonals() {
        let fen = "4k3/8/8/8/3Q4/8/8/4K3 w - - 0 1";
        assert!(attacked(fen, "d8", Side::White));
        assert!(attacked(fen, "h8", Side::White));
        assert!(attacked(fen, "a1", Side::White));
        assert!(!attacked(fen, "e6", Side::White));
    }

    #[test]
    fn only_the_given_side_counts() {
        // The White rook attacks e5, but Black doesn't.
        let fen = "4k3/8/8/8/8/8/8/R3K3 w - - 0 1";
        assert!(attacked(fen, "a5", Side::White));
        assert!(!attacked(fen, "a5", Side::Black));
    }

    /// The castling moves in a position, as (kingside, queenside).
    fn castles(fen: &str) -> (bool, bool) {
        let moves = moves_of(fen);
        let kingside = moves.iter().any(|m| m.get_flags() == MoveFlags::KingCastle);
        let queenside = moves
            .iter()
            .any(|m| m.get_flags() == MoveFlags::QueenCastle);
        (kingside, queenside)
    }

    #[test]
    fn no_castling_out_of_check() {
        assert_eq!(
            castles("4r1k1/8/8/8/8/8/8/R3K2R w KQ - 0 1"),
            (false, false)
        );
    }

    #[test]
    fn no_castling_through_an_attacked_square() {
        // f1 and d1 are the squares the king crosses.
        assert_eq!(castles("5rk1/8/8/8/8/8/8/R3K2R w KQ - 0 1"), (false, true));
        assert_eq!(castles("3rk3/8/8/8/8/8/8/R3K2R w KQ - 0 1"), (true, false));
    }

    #[test]
    fn no_castling_onto_an_attacked_square() {
        assert_eq!(castles("6rk/8/8/8/8/8/8/R3K2R w KQ - 0 1"), (false, true));
        assert_eq!(castles("2r1k3/8/8/8/8/8/8/R3K2R w KQ - 0 1"), (true, false));
    }

    #[test]
    fn queenside_castling_allowed_when_only_b1_is_attacked() {
        // The rook passes b1, the king doesn't, so an attack there is fine.
        assert_eq!(castles("1r2k3/8/8/8/8/8/8/R3K2R w KQ - 0 1"), (true, true));
    }

    #[test]
    fn no_castling_without_our_rook_in_the_corner() {
        assert_eq!(castles("4k3/8/8/8/8/8/8/4K2R w KQ - 0 1"), (true, false));
        // Another of our pieces in the corner doesn't count either.
        assert_eq!(castles("4k3/8/8/8/8/8/8/N3K2R w KQ - 0 1"), (true, false));
    }

    #[test]
    fn black_cannot_castle_through_an_attacked_square() {
        assert_eq!(castles("r3k2r/8/8/8/8/8/8/4KR2 b kq - 0 1"), (false, true));
    }

    #[test]
    fn castling_needs_rights_and_empty_squares() {
        let both = moves_of("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert!(both.contains(&mv("e1", "g1", MoveFlags::KingCastle)));
        assert!(both.contains(&mv("e1", "c1", MoveFlags::QueenCastle)));

        let no_rights = moves_of("4k3/8/8/8/8/8/8/R3K2R w - - 0 1");
        assert!(!no_rights.iter().any(|m| m.is_castle()));

        let blocked = moves_of("4k3/8/8/8/8/8/8/RN2K1NR w KQ - 0 1");
        assert!(!blocked.iter().any(|m| m.is_castle()));

        let black = moves_of("r3k2r/8/8/8/8/8/8/4K3 b kq - 0 1");
        assert!(black.contains(&mv("e8", "g8", MoveFlags::KingCastle)));
        assert!(black.contains(&mv("e8", "c8", MoveFlags::QueenCastle)));
    }

    #[test]
    fn attackers_to_finds_every_checker() {
        // Black king on e8 in double check from the rook on e1 and the knight on d6.
        let pos = Position::from_fen("4k3/8/3N4/8/8/8/8/4R1K1 b - - 0 1").unwrap();
        let checkers: Vec<Square> = attackers_to(&pos, sq("e8"), Side::White).collect();
        assert_eq!(checkers, vec![sq("e1"), sq("d6")]);
        assert!(attackers_to(&pos, sq("a8"), Side::White).is_empty());
    }
}
