//! Applying a move to a position (copy-make, D12), with the Zobrist hash
//! updated step by step instead of recomputed.

use super::zobrist::{KEYS, Zobrist};
use super::{Position, board::Board};
use crate::types::attacks::PAWN_ATTACKS;
use crate::types::*;

impl Position {
    /// Returns the position after `m`. `self` is left as it was, so there is
    /// no undo step (D12).
    ///
    /// `m` must be a pseudo-legal move in this position, such as one from
    /// `pseudo_legal_moves`; anything else is a bug in the caller.
    pub fn make_move(&self, m: Move) -> Position {
        let mut next = *self;
        self.make_move_into(m, &mut next);
        next
    }

    /// Writes the position after `m` into `out`, replacing whatever it held.
    /// Same as [`Position::make_move`], but the 128-byte position is copied
    /// once, straight into the caller's slot, instead of being returned and
    /// moved on (the search reuses one slot for all of a node's moves).
    pub fn make_move_into(&self, m: Move, out: &mut Position) {
        *out = *self;
        out.apply(m);
        // The full recompute is slow, so only debug builds (and every test)
        // check the incremental hash against it.
        debug_assert_eq!(
            out.zobrist_key,
            Zobrist::hash(out),
            "incremental hash differs after {m} in {}",
            self.to_fen()
        );
    }

    /// The same position with the other side to move: the "null move" of
    /// null-move pruning, where the side to move passes. En passant is
    /// cleared (the pawn that could take no longer gets the chance), the
    /// clocks advance as for a quiet move, and castling rights stay. The
    /// side to move must not be in check, since passing would then leave
    /// its king to be taken.
    pub fn pass_turn(&self) -> Position {
        let mut next = *self;
        if let Some(ep) = next.en_passant.take() {
            next.zobrist_key ^= KEYS.en_passant[ep.get_file() as usize];
        }
        next.half_move_clock = next.half_move_clock.saturating_add(1);
        if self.side_to_move == Side::Black {
            next.full_move_count += 1;
        }
        next.side_to_move = self.side_to_move.opposite();
        next.zobrist_key ^= KEYS.black_to_move;
        debug_assert_eq!(next.zobrist_key, Zobrist::hash(&next));
        next
    }

    /// Whether the side to move has a knight, bishop, rook or queen. With
    /// only king and pawns, passing can be better than every legal move
    /// (zugzwang), so null-move pruning is not used then.
    pub fn has_non_pawn_material(&self) -> bool {
        let us = self.side_to_move;
        let pawns_and_king = self.board.get_bitboard_of(PieceType::Pawn, us)
            | self.board.get_bitboard_of(PieceType::King, us);
        (self.board.occupancy[us as usize] & !pawns_and_king).is_not_empty()
    }

    fn apply(&mut self, m: Move) {
        let (from, to, flags) = m.decode();
        let us = self.side_to_move;
        let them = us.opposite();
        let (piece, _) = self
            .board
            .get_piece_at_square(from)
            .expect("a move starts on a piece");

        // The old en passant square and castling rights leave the hash; the
        // new ones go back in at the end.
        if let Some(ep) = self.en_passant.take() {
            self.zobrist_key ^= KEYS.en_passant[ep.get_file() as usize];
        }
        self.zobrist_key ^= KEYS.castling[self.castling_rights.as_u8() as usize];

        self.half_move_clock = self.half_move_clock.saturating_add(1);

        // Captures. En passant takes the pawn behind the target square.
        if flags == MoveFlags::EpCapture {
            let captured = behind(to, us);
            self.remove(captured, PieceType::Pawn, them);
            self.half_move_clock = 0;
        } else if m.is_capture() {
            let (captured, _) = self
                .board
                .get_piece_at_square(to)
                .expect("a capture lands on a piece");
            self.remove(to, captured, them);
            self.half_move_clock = 0;
        }

        // The piece itself; a promoting pawn arrives as the new piece.
        self.remove(from, piece, us);
        self.add(to, flags.get_promotion_piece().unwrap_or(piece), us);

        if piece == PieceType::Pawn {
            self.half_move_clock = 0;
            // After a double push, the square behind the pawn becomes the en
            // passant square, but only if an enemy pawn can capture onto it.
            // Stockfish does the same, so equal positions hash equally.
            if flags == MoveFlags::DoublePawnPush {
                let ep = behind(to, us);
                if is_en_passant_possible(&self.board, ep, them) {
                    self.en_passant = Some(ep);
                    self.zobrist_key ^= KEYS.en_passant[ep.get_file() as usize];
                }
            }
        }

        // Castling also moves the rook, from its corner to the square the
        // king crossed.
        if m.is_castle() {
            let rank = from.get_rank();
            let (rook_from, rook_to) = if flags == MoveFlags::KingCastle {
                (7, 5)
            } else {
                (0, 3)
            };
            self.remove(
                Square::new_from_file_rank(rook_from, rank),
                PieceType::Rook,
                us,
            );
            self.add(
                Square::new_from_file_rank(rook_to, rank),
                PieceType::Rook,
                us,
            );
        }

        self.castling_rights.update_for_move(from, to);
        self.zobrist_key ^= KEYS.castling[self.castling_rights.as_u8() as usize];

        if us == Side::Black {
            self.full_move_count += 1;
        }
        self.side_to_move = them;
        self.zobrist_key ^= KEYS.black_to_move;
    }

    #[inline(always)]
    fn add(&mut self, square: Square, piece: PieceType, side: Side) {
        self.board.add_piece(square, piece, side);
        self.zobrist_key ^= KEYS.pieces[Board::piece_index(piece, side)][square.get_index()];
    }

    #[inline(always)]
    fn remove(&mut self, square: Square, piece: PieceType, side: Side) {
        self.board.remove_piece(square, piece, side);
        self.zobrist_key ^= KEYS.pieces[Board::piece_index(piece, side)][square.get_index()];
    }
}

/// The square one step behind `square`, as seen by `side`: where a pawn of
/// `side` came from on its last step forward.
#[inline(always)]
fn behind(square: Square, side: Side) -> Square {
    match side {
        Side::White => Square::new(square.get_index() as u8 - 8),
        Side::Black => Square::new(square.get_index() as u8 + 8),
    }
}

/// Whether a pawn of `capturer` stands where it could capture onto `ep`.
/// These are the squares a pawn of the other colour on `ep` would attack.
#[inline(always)]
pub(crate) fn is_en_passant_possible(board: &Board, ep: Square, capturer: Side) -> bool {
    let pawns = board.get_bitboard_of(PieceType::Pawn, capturer);
    (PAWN_ATTACKS[capturer.opposite() as usize][ep.get_index()] & pawns).is_not_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::pseudo_legal_moves;
    use crate::position::DEFAULT_FEN;

    /// Finds the move `from`-`to` (and promotion piece, if any) among the
    /// generated moves, so tests only play moves the generator produces.
    fn find(pos: &Position, from: &str, to: &str, promotion: Option<PieceType>) -> Move {
        let from = Square::new_from_algebraic_notation(from).unwrap();
        let to = Square::new_from_algebraic_notation(to).unwrap();
        pseudo_legal_moves(pos)
            .iter()
            .find(|m| {
                m.get_from_square() == from
                    && m.get_to_square() == to
                    && m.get_flags().get_promotion_piece() == promotion
            })
            .unwrap_or_else(|| panic!("no move {from:?}-{to:?} in {}", pos.to_fen()))
    }

    /// Plays `moves` (as "e2e4" pairs) from `fen` and returns the FEN after.
    fn play(fen: &str, moves: &[&str]) -> String {
        let mut pos = Position::from_fen(fen).unwrap();
        for m in moves {
            pos = pos.make_move(find(&pos, &m[0..2], &m[2..4], None));
        }
        pos.to_fen()
    }

    #[test]
    fn quiet_move_ticks_the_half_move_clock() {
        assert_eq!(
            play(DEFAULT_FEN, &["g1f3"]),
            "rnbqkbnr/pppppppp/8/8/8/5N2/PPPPPPPP/RNBQKB1R b KQkq - 1 1"
        );
    }

    #[test]
    fn full_move_number_rises_after_black_moves() {
        assert_eq!(
            play(DEFAULT_FEN, &["g1f3", "g8f6"]),
            "rnbqkb1r/pppppppp/5n2/8/8/5N2/PPPPPPPP/RNBQKB1R w KQkq - 2 2"
        );
    }

    #[test]
    fn capture_removes_the_piece_and_resets_the_clock() {
        assert_eq!(
            play("4k3/8/8/3p4/4P3/8/8/4K3 w - - 5 1", &["e4d5"]),
            "4k3/8/8/3P4/8/8/8/4K3 b - - 0 1"
        );
    }

    #[test]
    fn double_push_sets_en_passant_only_when_a_pawn_can_take() {
        assert_eq!(
            play(DEFAULT_FEN, &["e2e4"]),
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"
        );
        assert_eq!(
            play("4k3/8/8/8/3p4/8/4P3/4K3 w - - 0 1", &["e2e4"]),
            "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1"
        );
        assert_eq!(
            play("4k3/4p3/8/3P4/8/8/8/4K3 b - - 0 1", &["e7e5"]),
            "4k3/8/8/3Pp3/8/8/8/4K3 w - e6 0 2"
        );
    }

    #[test]
    fn en_passant_removes_the_pawn_behind_the_target() {
        assert_eq!(
            play("4k3/8/8/8/3p4/8/4P3/4K3 w - - 0 1", &["e2e4", "d4e3"]),
            "4k3/8/8/8/8/4p3/8/4K3 w - - 0 2"
        );
        assert_eq!(
            play("4k3/4p3/8/3P4/8/8/8/4K3 b - - 0 1", &["e7e5", "d5e6"]),
            "4k3/8/4P3/8/8/8/8/4K3 b - - 0 2"
        );
    }

    #[test]
    fn en_passant_square_lasts_one_move() {
        assert_eq!(
            play("4k3/8/8/8/3p4/8/4P3/4K3 w - - 0 1", &["e2e4", "e8d8"]),
            "3k4/8/8/8/3pP3/8/8/4K3 w - - 1 2"
        );
    }

    #[test]
    fn every_promotion_by_push_and_capture() {
        let pos = Position::from_fen("n3k3/1P6/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        for (piece, letter) in [
            (PieceType::Knight, 'N'),
            (PieceType::Bishop, 'B'),
            (PieceType::Rook, 'R'),
            (PieceType::Queen, 'Q'),
        ] {
            let pushed = pos.make_move(find(&pos, "b7", "b8", Some(piece)));
            assert_eq!(
                pushed.to_fen(),
                format!("n{letter}2k3/8/8/8/8/8/8/4K3 b - - 0 1")
            );
            let captured = pos.make_move(find(&pos, "b7", "a8", Some(piece)));
            assert_eq!(
                captured.to_fen(),
                format!("{letter}3k3/8/8/8/8/8/8/4K3 b - - 0 1")
            );
        }
        let black = Position::from_fen("4k3/8/8/8/8/8/6p1/4K3 b - - 0 1").unwrap();
        let promoted = black.make_move(find(&black, "g2", "g1", Some(PieceType::Queen)));
        assert_eq!(promoted.to_fen(), "4k3/8/8/8/8/8/8/4K1q1 w - - 0 2");
    }

    const CASTLING: &str = "r3k2r/8/8/8/8/8/8/R3K2R";

    #[test]
    fn castling_moves_the_rook_and_drops_that_sides_rights() {
        let white = format!("{CASTLING} w KQkq - 0 1");
        assert_eq!(
            play(&white, &["e1g1"]),
            "r3k2r/8/8/8/8/8/8/R4RK1 b kq - 1 1"
        );
        assert_eq!(
            play(&white, &["e1c1"]),
            "r3k2r/8/8/8/8/8/8/2KR3R b kq - 1 1"
        );
        let black = format!("{CASTLING} b KQkq - 0 1");
        assert_eq!(
            play(&black, &["e8g8"]),
            "r4rk1/8/8/8/8/8/8/R3K2R w KQ - 1 2"
        );
        assert_eq!(
            play(&black, &["e8c8"]),
            "2kr3r/8/8/8/8/8/8/R3K2R w KQ - 1 2"
        );
    }

    #[test]
    fn king_and_rook_moves_and_rook_captures_lose_rights() {
        let fen = format!("{CASTLING} w KQkq - 0 1");
        assert_eq!(play(&fen, &["e1e2"]), "r3k2r/8/8/8/8/8/4K3/R6R b kq - 1 1");
        assert_eq!(play(&fen, &["a1a2"]), "r3k2r/8/8/8/8/8/R7/4K2R b Kkq - 1 1");
        // Capturing the h8 rook also takes Black's kingside right.
        assert_eq!(play(&fen, &["h1h8"]), "r3k2R/8/8/8/8/8/8/R3K3 b Qq - 0 1");
    }

    #[test]
    fn original_position_is_unchanged() {
        let pos = Position::from_fen(DEFAULT_FEN).unwrap();
        let _ = pos.make_move(find(&pos, "e2", "e4", None));
        assert_eq!(pos.to_fen(), DEFAULT_FEN);
    }

    #[test]
    fn same_position_by_two_move_orders_hashes_the_same() {
        let start = Position::from_fen(DEFAULT_FEN).unwrap();
        let a = Position::from_fen(&play(DEFAULT_FEN, &["g1f3", "g8f6", "f3g1", "f6g8"])).unwrap();
        assert_eq!(a.zobrist_key, start.zobrist_key);

        let b1 = play(DEFAULT_FEN, &["e2e4", "e7e5", "g1f3", "b8c6"]);
        let b2 = play(DEFAULT_FEN, &["g1f3", "b8c6", "e2e4", "e7e5"]);
        let (b1, b2) = (
            Position::from_fen(&b1).unwrap(),
            Position::from_fen(&b2).unwrap(),
        );
        assert_eq!(b1.zobrist_key, b2.zobrist_key);
    }

    #[test]
    fn incremental_hash_matches_full_recompute_two_plies_deep() {
        // make_move checks its hash with debug_assert, so playing every move
        // to depth 2 from the standard perft positions tests every kind of
        // move against the full recompute.
        let fens = [
            DEFAULT_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        ];
        for fen in fens {
            let pos = Position::from_fen(fen).unwrap();
            for m in pseudo_legal_moves(&pos).iter() {
                let child = pos.make_move(m);
                assert_eq!(child.zobrist_key, Zobrist::hash(&child));
                for m2 in pseudo_legal_moves(&child).iter() {
                    let grandchild = child.make_move(m2);
                    assert_eq!(grandchild.zobrist_key, Zobrist::hash(&grandchild));
                }
            }
        }
    }

    #[test]
    fn pass_turn_flips_the_side_and_clears_en_passant() {
        let pos = Position::from_fen("4k3/8/8/8/3pP3/8/8/4K3 b - e3 3 7").unwrap();
        let passed = pos.pass_turn();
        assert_eq!(passed.to_fen(), "4k3/8/8/8/3pP3/8/8/4K3 w - - 4 8");
        assert_eq!(passed.zobrist_key, Zobrist::hash(&passed));
        let back = passed.pass_turn();
        assert_eq!(back.board, pos.board);
        assert_eq!(back.side_to_move, pos.side_to_move);
        // Back to the same board and side, but en passant is gone.
        let without_ep = Position::from_fen("4k3/8/8/8/3pP3/8/8/4K3 b - - 0 1").unwrap();
        assert_eq!(back.zobrist_key, without_ep.zobrist_key);
    }

    #[test]
    fn pass_turn_hash_matches_full_recompute() {
        let fens = [
            DEFAULT_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        ];
        for fen in fens {
            let pos = Position::from_fen(fen).unwrap();
            let passed = pos.pass_turn();
            assert_eq!(passed.zobrist_key, Zobrist::hash(&passed), "{fen}");
            assert_ne!(passed.zobrist_key, pos.zobrist_key, "{fen}");
            assert_eq!(passed.en_passant, None);
            assert_eq!(passed.castling_rights, pos.castling_rights);
        }
    }

    #[test]
    fn non_pawn_material_is_anything_but_king_and_pawns() {
        let has = |fen: &str| Position::from_fen(fen).unwrap().has_non_pawn_material();
        assert!(!has("4k3/pppp4/8/8/8/8/PPPP4/4K3 w - - 0 1"));
        assert!(has("4k3/pppp4/8/8/8/8/PPPP4/4KN2 w - - 0 1"));
        // Only the side to move counts.
        assert!(!has("4k3/pppp4/8/8/8/8/PPPP4/4KN2 b - - 0 1"));
        assert!(has(DEFAULT_FEN));
    }
}
