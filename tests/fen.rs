//! FEN parsing through the public API.

use drochess::position::Position;
use drochess::types::{Side, Square};

const EMPTY_KINGS: &str = "4k3/8/8/8/8/8/8/4K3";

fn rights_of(castling: &str) -> drochess::position::castling_rights::CastlingRights {
    let fen = format!("{EMPTY_KINGS} w {castling} - 0 1");
    Position::from_fen(&fen)
        .unwrap_or_else(|e| panic!("{fen} should parse: {e}"))
        .castling_rights
}

#[test]
fn castling_all_four_rights() {
    let r = rights_of("KQkq");
    assert!(r.can_castle_kingside(Side::White));
    assert!(r.can_castle_queenside(Side::White));
    assert!(r.can_castle_kingside(Side::Black));
    assert!(r.can_castle_queenside(Side::Black));
}

#[test]
fn castling_black_only() {
    let r = rights_of("kq");
    assert!(!r.can_castle(Side::White));
    assert!(r.can_castle_kingside(Side::Black));
    assert!(r.can_castle_queenside(Side::Black));
}

#[test]
fn castling_dash_means_none() {
    let r = rights_of("-");
    assert!(!r.can_castle(Side::White));
    assert!(!r.can_castle(Side::Black));
}

#[test]
fn castling_partial_fields() {
    let r = rights_of("KQ");
    assert!(r.can_castle_kingside(Side::White));
    assert!(r.can_castle_queenside(Side::White));
    assert!(!r.can_castle(Side::Black));

    let r = rights_of("Kq");
    assert!(r.can_castle_kingside(Side::White));
    assert!(!r.can_castle_queenside(Side::White));
    assert!(!r.can_castle_kingside(Side::Black));
    assert!(r.can_castle_queenside(Side::Black));
}

#[test]
fn castling_bad_fields_are_rejected() {
    for bad in ["", "KK", "KQkqK", "x", "K-", "--"] {
        let fen = format!("{EMPTY_KINGS} w {bad} - 0 1");
        assert!(
            Position::from_fen(&fen).is_err(),
            "{bad:?} should be rejected"
        );
    }
}

// Black pawns on c4 and f4 can capture onto d3 and e3 en passant.
const TWO_PAWNS: &str = "4k3/8/8/8/2pPPp2/8/8/4K3";

#[test]
fn en_passant_files_hash_differently() {
    let d3 = Position::from_fen(&format!("{TWO_PAWNS} b - d3 0 1")).unwrap();
    let e3 = Position::from_fen(&format!("{TWO_PAWNS} b - e3 0 1")).unwrap();
    let none = Position::from_fen(&format!("{TWO_PAWNS} b - - 0 1")).unwrap();
    assert_ne!(d3.zobrist_key, e3.zobrist_key);
    assert_ne!(d3.zobrist_key, none.zobrist_key);
    assert_ne!(e3.zobrist_key, none.zobrist_key);
}

#[test]
fn en_passant_on_the_wrong_rank_is_rejected() {
    // Black to move: the square must be on rank 3. White to move: rank 6.
    for bad in [
        format!("{TWO_PAWNS} b - e6 0 1"),
        format!("{TWO_PAWNS} b - e4 0 1"),
        format!("{EMPTY_KINGS} w - e3 0 1"),
        format!("{EMPTY_KINGS} w - e1 0 1"),
    ] {
        assert!(
            Position::from_fen(&bad).is_err(),
            "{bad} should be rejected"
        );
    }
}

#[test]
fn en_passant_garbage_is_rejected() {
    for bad in ["e", "e33", "z3", "33", "--"] {
        let fen = format!("{EMPTY_KINGS} w - {bad} 0 1");
        assert!(
            Position::from_fen(&fen).is_err(),
            "{bad:?} should be rejected"
        );
    }
}

#[test]
fn en_passant_square_is_stored() {
    let p = Position::from_fen(&format!("{TWO_PAWNS} b - e3 0 1")).unwrap();
    assert_eq!(p.en_passant, Square::new_from_algebraic_notation("e3"));

    let p = Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1").unwrap();
    assert_eq!(p.en_passant, Square::new_from_algebraic_notation("d6"));

    let p = Position::from_fen(&format!("{TWO_PAWNS} b - - 0 1")).unwrap();
    assert_eq!(p.en_passant, None);
}

#[test]
fn en_passant_square_without_a_capturer_is_dropped() {
    // After 1.e4 no Black pawn can take on e3, so the square is dropped and
    // the position equals (and hashes like) the one written with `-`.
    let with =
        Position::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1").unwrap();
    let without =
        Position::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1").unwrap();
    assert_eq!(with.en_passant, None);
    assert_eq!(with, without);
}

#[test]
fn full_move_counter_above_255() {
    let p = Position::from_fen(&format!("{EMPTY_KINGS} w - - 0 300")).unwrap();
    assert_eq!(u32::from(p.full_move_count), 300);
}

#[test]
fn to_fen_round_trips() {
    let fens = [
        // The six standard perft positions (Chess Programming Wiki)
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        // En passant, both sides to move
        "rnbqkbnr/ppp1pppp/8/8/3pP3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 3",
        "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        // Partial and no castling rights, large counters
        "r3k2r/8/8/8/8/8/8/R3K2R w Kq - 12 40",
        "4k3/8/8/8/8/8/8/4K3 b - - 99 300",
    ];
    for fen in fens {
        let position = Position::from_fen(fen).unwrap();
        assert_eq!(position.to_fen(), fen);
    }
}

#[test]
fn to_fen_writes_castling_in_standard_order() {
    let position = Position::from_fen(&format!("{EMPTY_KINGS} w qkQK - 0 1")).unwrap();
    assert!(position.to_fen().contains(" KQkq "));
}
