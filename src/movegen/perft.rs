//! Perft: counting the positions reached after every sequence of legal moves
//! of a given length. The counts for well-known positions are published, so
//! matching them is the standard test of a move generator (D22).

use super::{legal_moves, make_move_if_legal, pseudo_legal_moves};
use crate::position::Position;
use crate::types::Move;

/// The number of leaf positions `depth` moves (plies) from `pos`.
///
/// At depth 1 the legal moves are counted without being played ("bulk
/// counting", as in Stockfish's perft), which saves the most expensive step.
pub fn perft(pos: &Position, depth: u8) -> u64 {
    match depth {
        0 => 1,
        1 => pseudo_legal_moves(pos)
            .iter()
            .filter(|&m| make_move_if_legal(pos, m).is_some())
            .count() as u64,
        _ => pseudo_legal_moves(pos)
            .iter()
            .filter_map(|m| make_move_if_legal(pos, m))
            .map(|child| perft(&child, depth - 1))
            .sum(),
    }
}

/// Perft split by first move. When a total is wrong, comparing this list
/// with another engine's (Stockfish: `go perft N`) shows which move's
/// subtree is off.
pub fn perft_divide(pos: &Position, depth: u8) -> Vec<(Move, u64)> {
    if depth == 0 {
        return Vec::new();
    }
    legal_moves(pos)
        .into_iter()
        .map(|m| (m, perft(&pos.make_move(m), depth - 1)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The six standard positions with their published counts by depth,
    // starting at depth 1 (https://www.chessprogramming.org/Perft_Results).
    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const START_COUNTS: [u64; 6] = [20, 400, 8_902, 197_281, 4_865_609, 119_060_324];

    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
    const KIWIPETE_COUNTS: [u64; 5] = [48, 2_039, 97_862, 4_085_603, 193_690_690];

    const POSITION_3: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
    const POSITION_3_COUNTS: [u64; 6] = [14, 191, 2_812, 43_238, 674_624, 11_030_083];

    const POSITION_4: &str = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
    const POSITION_4_COUNTS: [u64; 5] = [6, 264, 9_467, 422_333, 15_833_292];

    const POSITION_5: &str = "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8";
    const POSITION_5_COUNTS: [u64; 5] = [44, 1_486, 62_379, 2_103_487, 89_941_194];

    const POSITION_6: &str =
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10";
    const POSITION_6_COUNTS: [u64; 5] = [46, 2_079, 89_890, 3_894_594, 164_075_551];

    /// Checks every depth from 1 up to `max_depth`.
    #[test]
    fn the_capture_generator_matches_filtering_on_perft_positions() {
        // Every position up to two moves below each perft position, which
        // between them have promotions, en passant and castling.
        for fen in [
            START, KIWIPETE, POSITION_3, POSITION_4, POSITION_5, POSITION_6,
        ] {
            let pos = Position::from_fen(fen).unwrap();
            crate::movegen::assert_captures_match_filtering(&pos, 2);
        }
    }

    fn check(fen: &str, counts: &[u64], max_depth: u8) {
        let pos = Position::from_fen(fen).unwrap();
        for depth in 1..=max_depth {
            assert_eq!(
                perft(&pos, depth),
                counts[depth as usize - 1],
                "perft({depth}) of {fen}"
            );
        }
    }

    // Shallow runs, part of every `cargo test`.

    #[test]
    fn perft_start_position() {
        check(START, &START_COUNTS, 3);
    }

    #[test]
    fn perft_kiwipete() {
        check(KIWIPETE, &KIWIPETE_COUNTS, 3);
    }

    #[test]
    fn perft_position_3() {
        check(POSITION_3, &POSITION_3_COUNTS, 3);
    }

    #[test]
    fn perft_position_4() {
        check(POSITION_4, &POSITION_4_COUNTS, 3);
    }

    #[test]
    fn perft_position_5() {
        check(POSITION_5, &POSITION_5_COUNTS, 3);
    }

    #[test]
    fn perft_position_6() {
        check(POSITION_6, &POSITION_6_COUNTS, 3);
    }

    #[test]
    fn divide_adds_up_to_perft() {
        let pos = Position::from_fen(KIWIPETE).unwrap();
        let divide = perft_divide(&pos, 2);
        assert_eq!(divide.len(), 48);
        assert_eq!(divide.iter().map(|(_, n)| n).sum::<u64>(), 2_039);
    }

    #[test]
    fn perft_depth_0_is_one_position() {
        let pos = Position::from_fen(START).unwrap();
        assert_eq!(perft(&pos, 0), 1);
        assert!(perft_divide(&pos, 0).is_empty());
    }

    // Deep runs. CI runs them in a release build (job "Slow tests (release)");
    // by hand: `cargo test --release -- --ignored`.

    #[test]
    #[ignore]
    fn perft_start_position_deep() {
        check(START, &START_COUNTS, 6);
    }

    #[test]
    #[ignore]
    fn perft_kiwipete_deep() {
        check(KIWIPETE, &KIWIPETE_COUNTS, 5);
    }

    #[test]
    #[ignore]
    fn perft_position_3_deep() {
        check(POSITION_3, &POSITION_3_COUNTS, 6);
    }

    #[test]
    #[ignore]
    fn perft_position_4_deep() {
        check(POSITION_4, &POSITION_4_COUNTS, 5);
    }

    #[test]
    #[ignore]
    fn perft_position_5_deep() {
        check(POSITION_5, &POSITION_5_COUNTS, 5);
    }

    #[test]
    #[ignore]
    fn perft_position_6_deep() {
        check(POSITION_6, &POSITION_6_COUNTS, 5);
    }
}
