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

const TWO_PAWNS: &str = "4k3/8/8/8/3PP3/8/8/4K3";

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
fn full_move_counter_above_255() {
    let p = Position::from_fen(&format!("{EMPTY_KINGS} w - - 0 300")).unwrap();
    assert_eq!(u32::from(p.full_move_count), 300);
}
