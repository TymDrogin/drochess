//! Move ordering: where the search decides which move to try first.
//!
//! Alpha-beta cuts off the most when the best moves come first. The search
//! orders its moves with [`order_moves`], in stages: the move it already
//! believes in, then the captures by MVV-LVA, then the quiet moves. Killer
//! moves and the history heuristic will become later stages. Quiescence
//! search, whose list holds only captures and promotions, sorts it with
//! [`sort_by_mvv_lva`] alone.

use crate::eval::PIECE_VALUES;
use crate::position::Position;
use crate::types::{Move, PieceType};

/// The order key of a move for MVV-LVA; a higher key is searched first. A
/// quiet move has key 0. A capture has the victim's value in the high bits,
/// so the most valuable victim wins, and in the low bits a number that is
/// smaller for a more valuable attacker, so among equal victims the least
/// valuable attacker wins. En passant takes a pawn, and a capture that
/// promotes is a capture.
#[inline]
fn capture_key(pos: &Position, m: Move) -> u16 {
    if !m.is_capture() {
        return 0;
    }
    let (from, to, _) = m.decode();
    let victim = if m.is_ep_capture() {
        PieceType::Pawn
    } else {
        pos.board
            .get_piece_at_square(to)
            .map_or(PieceType::Pawn, |(pt, _)| pt)
    };
    let attacker = pos
        .board
        .get_piece_at_square(from)
        .map_or(PieceType::Pawn, |(pt, _)| pt);
    // The king is worth 0 in PIECE_VALUES but is the most valuable attacker.
    let attacker_value = if attacker == PieceType::King {
        PIECE_VALUES[PieceType::Queen as usize] + 1
    } else {
        PIECE_VALUES[attacker as usize]
    };
    // Values are at most 901: in units of 10 they fit in 7 bits, and the
    // top bit marks a capture, so every capture outranks every quiet move.
    (1 << 15)
        | ((PIECE_VALUES[victim as usize] / 10) as u16) << 7
        | (127 - (attacker_value / 10) as u16)
}

/// Orders `moves` for the search, in stages:
///
/// 1. `first`, if it is in the list: the table's best move, or at the root
///    the previous round's best move.
/// 2. The captures, in MVV-LVA order ([`sort_by_mvv_lva`]).
/// 3. The quiet moves, in their old (generation) order for now; killer moves
///    and the history heuristic will order them later.
///
/// The list can be any length. `first` is only moved forward when it is
/// found in `moves`, the list made for this position. That is what makes a
/// move remembered in the transposition table safe to play: a move stored
/// for another position that shares the key, which can happen though it's
/// very unlikely, isn't in the list, and is then simply not moved forward.
pub(super) fn order_moves(pos: &Position, moves: &mut [Move], first: Option<Move>) {
    // Stage 1: the first move. Moves before `placed` are already placed.
    let mut placed = 0;
    if let Some(first) = first {
        if let Some(i) = moves.iter().position(|&m| m == first) {
            moves[..=i].rotate_right(1);
            placed = 1;
        }
    }
    // Stage 2: one stable pass moves the captures to the front: each capture
    // found rotates into place, which shifts the quiet moves before it back
    // by one. Only the captures, usually a handful, are looked up and sorted.
    let mut captures = placed;
    for i in placed..moves.len() {
        if moves[i].is_capture() {
            moves[captures..=i].rotate_right(1);
            captures += 1;
        }
    }
    sort_by_mvv_lva(pos, &mut moves[placed..captures]);
    // Stage 3: the quiet moves stay in generation order.
}

/// Sorts `captures` by MVV-LVA, the highest [`capture_key`] first. It
/// expects captures and promotions and does not separate out quiet moves: a
/// promotion that captures nothing has key 0 and sorts last. The sort is
/// stable, so equal keys keep their old (generation) order.
pub(super) fn sort_by_mvv_lva(pos: &Position, captures: &mut [Move]) {
    // Each key is computed once: a comparison sort would recompute it on
    // every comparison, and each key looks up two pieces.
    const MAX_KEYED: usize = 64;
    let n = captures.len();
    if n <= 1 {
        return;
    }
    if n > MAX_KEYED {
        captures.sort_by_key(|&m| std::cmp::Reverse(capture_key(pos, m)));
        return;
    }
    let mut keys = [0u16; MAX_KEYED];
    for (key, &m) in keys.iter_mut().zip(captures.iter()) {
        *key = capture_key(pos, m);
    }
    // Insertion sort, highest key first. It is stable, like the sort above,
    // and fast for the handful of captures a position usually has.
    for i in 1..n {
        let (key, m) = (keys[i], captures[i]);
        let mut j = i;
        while j > 0 && keys[j - 1] < key {
            keys[j] = keys[j - 1];
            captures[j] = captures[j - 1];
            j -= 1;
        }
        keys[j] = key;
        captures[j] = m;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::pseudo_legal_moves;

    #[test]
    fn captures_come_first_by_victim_then_attacker() {
        // White: pawn b3, knight d4, queen d1, king h1. Black: queen a4,
        // rook e6, pawns b5 and f5. The pawn takes the queen, the knight
        // takes the rook, and then the knight takes the two pawns.
        let pos = Position::from_fen("7k/8/4r3/1p3p2/q2N4/1P6/8/3Q3K w - - 0 1").unwrap();
        let mut moves = pseudo_legal_moves(&pos);
        let generated = moves.clone();
        order_moves(&pos, &mut moves, None);
        let uci: Vec<String> = moves.iter().map(|m| m.to_uci()).collect();
        assert_eq!(&uci[..2], ["b3a4", "d4e6"]);
        assert_eq!(moves.iter().filter(|m| m.is_capture()).count(), 4);
        assert!(moves[..4].iter().all(|m| m.is_capture()));
        assert!(moves[4..].iter().all(|m| !m.is_capture()));
        // The quiet moves keep their generation order.
        let quiet =
            |ms: &[Move]| -> Vec<Move> { ms.iter().copied().filter(|m| !m.is_capture()).collect() };
        assert_eq!(quiet(&moves), quiet(&generated));
    }

    #[test]
    fn ordering_a_list_longer_than_any_legal_list_does_not_panic() {
        // A pseudo-legal list is not bounded by 218, the most legal moves.
        let pos = Position::from_fen(crate::position::DEFAULT_FEN).unwrap();
        let one = pseudo_legal_moves(&pos);
        let mut moves: Vec<Move> = one.iter().cycle().take(300).copied().collect();
        order_moves(&pos, &mut moves, None);
        assert_eq!(moves.len(), 300);
    }

    #[test]
    fn sort_by_mvv_lva_puts_a_quiet_queen_promotion_last() {
        // White: pawn a7 (it can promote on a8 or take the rook on b8),
        // knight d4, king h1. Black: rook b8, pawn e6, king h8.
        let pos = Position::from_fen("1r5k/P7/4p3/8/3N4/8/8/7K w - - 0 1").unwrap();
        let mut moves = crate::movegen::pseudo_legal_captures(&pos);
        sort_by_mvv_lva(&pos, &mut moves);
        let uci: Vec<String> = moves.iter().map(|m| m.to_uci()).collect();
        assert_eq!(uci, ["a7b8q", "a7b8r", "a7b8b", "a7b8n", "d4e6", "a7a8q"]);
    }

    #[test]
    fn the_first_move_goes_in_front_only_if_it_is_in_the_list() {
        let pos = Position::from_fen("7k/8/4r3/1p3p2/q2N4/1P6/8/3Q3K w - - 0 1").unwrap();
        let mut by_mvv_lva = pseudo_legal_moves(&pos);
        order_moves(&pos, &mut by_mvv_lva, None);
        // A quiet move asked for first goes in front; the rest keep the
        // order they have without it.
        let quiet = *by_mvv_lva.last().unwrap();
        let mut moves = pseudo_legal_moves(&pos);
        order_moves(&pos, &mut moves, Some(quiet));
        let rest: Vec<Move> = by_mvv_lva.iter().copied().filter(|&m| m != quiet).collect();
        assert_eq!((moves[0], &moves[1..]), (quiet, &rest[..]));
        // A move from elsewhere (Black's h8g8) changes nothing.
        let foreign = Move::encode(
            crate::types::Square::new(63),
            crate::types::Square::new(62),
            crate::types::MoveFlags::Quiet,
        );
        let mut moves = pseudo_legal_moves(&pos);
        order_moves(&pos, &mut moves, Some(foreign));
        assert_eq!(moves, by_mvv_lva);
    }
}
