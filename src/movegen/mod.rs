pub mod constants;
pub mod masks;
pub mod sliders;

use crate::position::Position;
use crate::types::*;
use constants::*;
use masks::*;
use sliders::*;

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
pub fn pseudo_legal_moves(pos: &Position) -> Vec<Move> {
    // 218 is the most moves any legal chess position has, so the list never
    // grows after this allocation.
    let mut moves = Vec::with_capacity(218);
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
fn knight_moves(pos: &Position, masks: &Masks, moves: &mut Vec<Move>) {
    for from in pos
        .board
        .get_bitboard_of(PieceType::Knight, pos.side_to_move)
    {
        let attacks = KNIGHT_ATTACKS[from.get_index()];
        push_piece_moves(from, attacks & masks.targets, masks.enemies, moves);
    }
}

#[inline(always)]
fn bishop_moves(pos: &Position, masks: &Masks, moves: &mut Vec<Move>) {
    for from in pos
        .board
        .get_bitboard_of(PieceType::Bishop, pos.side_to_move)
    {
        let attacks = bishop_attacks(from, masks.occupancy);
        push_piece_moves(from, attacks & masks.targets, masks.enemies, moves);
    }
}

#[inline(always)]
fn rook_moves(pos: &Position, masks: &Masks, moves: &mut Vec<Move>) {
    for from in pos.board.get_bitboard_of(PieceType::Rook, pos.side_to_move) {
        let attacks = rook_attacks(from, masks.occupancy);
        push_piece_moves(from, attacks & masks.targets, masks.enemies, moves);
    }
}

#[inline(always)]
fn queen_moves(pos: &Position, masks: &Masks, moves: &mut Vec<Move>) {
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
fn king_moves(pos: &Position, masks: &Masks, moves: &mut Vec<Move>) {
    for from in pos.board.get_bitboard_of(PieceType::King, pos.side_to_move) {
        let attacks = KING_ATTACKS[from.get_index()];
        push_piece_moves(from, attacks & masks.targets, masks.enemies, moves);
    }
}

/// Adds a move from `from` to each square in `destinations`, flagged as a
/// capture when an enemy piece stands there.
fn push_piece_moves(
    from: Square,
    destinations: Bitboard,
    enemies: Bitboard,
    moves: &mut Vec<Move>,
) {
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
fn pawn_moves(pos: &Position, masks: &Masks, moves: &mut Vec<Move>) {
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

/// Adds a pawn move to each square in `destinations`, coming from `dir` back.
fn push_pawn_moves(destinations: u64, dir: i32, flags: MoveFlags, moves: &mut Vec<Move>) {
    for to in Bitboard::new(destinations) {
        moves.push(Move::encode(from_square(to, dir), to, flags));
    }
}

/// Adds the four promotions to each square in `destinations`.
fn push_promotions(destinations: u64, dir: i32, flags: &[MoveFlags; 4], moves: &mut Vec<Move>) {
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

// Castling only checks the rights and that the squares between king and rook
// are empty. Whether the king is in check or crosses an attacked square, and
// whether the rook is really there, is checked in M3.3.
#[inline(always)]
fn castling_moves(pos: &Position, masks: &Masks, moves: &mut Vec<Move>) {
    let us = pos.side_to_move;
    let side = us as usize;
    let rights = pos.castling_rights;
    let king_start = Square::new(CASTLING_KING_START_INDEX[side]);

    if rights.can_castle_kingside(us)
        && (CASTLING_KINGSIDE_OCCUPANCY_MASK[side] & masks.occupancy).is_empty()
    {
        let king_end = Square::new(CASTLING_KING_KINGSIDE_END_INDEX[side]);
        moves.push(Move::encode(king_start, king_end, MoveFlags::KingCastle));
    }
    if rights.can_castle_queenside(us)
        && (CASTLING_QUEENSIDE_OCCUPANCY_MASK[side] & masks.occupancy).is_empty()
    {
        let king_end = Square::new(CASTLING_KING_QUEENSIDE_END_INDEX[side]);
        moves.push(Move::encode(king_start, king_end, MoveFlags::QueenCastle));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::DEFAULT_FEN;

    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

    fn moves_of(fen: &str) -> Vec<Move> {
        pseudo_legal_moves(&Position::from_fen(fen).unwrap())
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
            for m in pseudo_legal_moves(&pos) {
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
}
