//! FEN parsing through the public API.

use drochess::position::Position;
use drochess::types::Side;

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
