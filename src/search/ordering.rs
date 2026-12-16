//! Move ordering: where the search decides which move to try first.
//!
//! Alpha-beta cuts off the most when the best moves come first. The search
//! orders its moves with [`order_moves`]: a move it already believes in first
//! (the table's best move, or at the root the previous round's best move),
//! then the captures by MVV-LVA, then the quiet moves in generation order.
//! Killer moves and the history heuristic will live here later.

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

/// Orders `moves` for the search: `first` in front, if it is in the list,
/// then the captures in MVV-LVA order, then the quiet moves in their old
/// (generation) order. The list can be any length.
///
/// `first` is only moved forward when it is found in `moves`, the list made
/// for this position. That is what makes a move remembered in the
/// transposition table safe to play: a move stored for another position
/// that shares the key, which can happen though it's very unlikely, isn't
/// in the list, and is then simply not moved forward.
pub(super) fn order_moves(pos: &Position, moves: &mut [Move], first: Option<Move>) {
    let mut placed = 0; // Moves before this index are already placed.
    if let Some(first) = first {
        if let Some(i) = moves.iter().position(|&m| m == first) {
            moves[..=i].rotate_right(1);
            placed = 1;
        }
    }
    order_captures(pos, &mut moves[placed..]);
}

/// Puts the captures of `moves` first, in MVV-LVA order, and keeps the quiet
/// moves after them in their old order. The list can be any length.
fn order_captures(pos: &Position, moves: &mut [Move]) {
    // One stable pass moves the captures to the front: each capture found
    // rotates into place, which shifts the quiet moves before it back by one.
    let mut captures = 0;
    for i in 0..moves.len() {
        if moves[i].is_capture() {
            moves[captures..=i].rotate_right(1);
            captures += 1;
        }
    }
    // Only the captures, usually a handful, are looked up and sorted. The
    // sort is stable, so equal keys keep their generation order.
    if captures > 1 {
        moves[..captures].sort_by_key(|&m| std::cmp::Reverse(capture_key(pos, m)));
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
        order_captures(&pos, &mut moves);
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
        order_captures(&pos, &mut moves);
        assert_eq!(moves.len(), 300);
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
