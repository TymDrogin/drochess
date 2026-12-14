//! The Zobrist hash must change whenever any field it covers changes.

use drochess::position::Position;

fn hash(fen: &str) -> u64 {
    Position::from_fen(fen)
        .unwrap_or_else(|e| panic!("{fen} should parse: {e}"))
        .zobrist_key
}

#[test]
fn every_field_changes_the_hash() {
    let fens = [
        // Side to move and every castling combination on one board
        "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w - - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R b - - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w K - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R b K - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w Q - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w k - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w q - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w KQk - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w KQq - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w Kkq - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w Qkq - 0 1",
        // One piece moved
        "r3k2r/8/8/8/8/8/8/1R2K2R w KQkq - 0 1",
        // En passant: none, and two different files
        "4k3/8/8/8/2pPPp2/8/8/4K3 b - - 0 1",
        "4k3/8/8/8/2pPPp2/8/8/4K3 b - d3 0 1",
        "4k3/8/8/8/2pPPp2/8/8/4K3 b - e3 0 1",
    ];
    for (i, a) in fens.iter().enumerate() {
        for b in &fens[i + 1..] {
            assert_ne!(hash(a), hash(b), "same hash for\n  {a}\n  {b}");
        }
    }
}
