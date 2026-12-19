//! `bench`: a fixed workload whose node count and speed are compared between
//! builds (D17, D23). It runs from the console (`bench [depth]`) or from the
//! command line (`drochess bench [depth]`), as in Stockfish and Ethereal, so
//! match and testing tools can call it without speaking UCI.
//!
//! Each position is searched to a fixed depth, so the total node count is a
//! fingerprint of search behaviour: it changes only when the search does.
//! (Until M6.1 the positions were counted with perft instead.)
//!
//! `bench` has its own transposition table, of the size the `Hash` option
//! sets, and empties it before each position, so each position's count is
//! the same whatever ran before it.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use super::{StartingPosition, set_up};
use crate::config::EngineConfig;
use crate::search::search;
use crate::search::tt::TranspositionTable;

/// The depth `bench` uses when none is given: 6 half-moves, the same as the
/// default depth of `go` (D34). With the default table a release-build run
/// takes a few seconds, and its node count is the reference number.
pub const DEFAULT_BENCH_DEPTH: u8 = 6;

/// The seed for picking among equally good moves. The choice doesn't change
/// the node count, but a fixed seed keeps `bench` fully repeatable.
const BENCH_SEED: u64 = 1;

/// The positions, from Stockfish's `benchmark.cpp` without its Chess960
/// ones: openings, middlegames, endgames, mates to find and stalemates. A FEN may
/// be followed by `moves …`, as in a UCI `position` command.
pub(crate) const POSITIONS: [&str; 49] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 10",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 11",
    "4rrk1/pp1n3p/3q2pQ/2p1pb2/2PP4/2P3N1/P2B2PP/4RRK1 b - - 7 19",
    "rq3rk1/ppp2ppp/1bnpb3/3N2B1/3NP3/7P/PPPQ1PP1/2KR3R w - - 7 14 moves d4e6",
    "r1bq1r1k/1pp1n1pp/1p1p4/4p2Q/4Pp2/1BNP4/PPP2PPP/3R1RK1 w - - 2 14 moves g2g4",
    "r3r1k1/2p2ppp/p1p1bn2/8/1q2P3/2NPQN2/PPP3PP/R4RK1 b - - 2 15",
    "r1bbk1nr/pp3p1p/2n5/1N4p1/2Np1B2/8/PPP2PPP/2KR1B1R w kq - 0 13",
    "r1bq1rk1/ppp1nppp/4n3/3p3Q/3P4/1BP1B3/PP1N2PP/R4RK1 w - - 1 16",
    "4r1k1/r1q2ppp/ppp2n2/4P3/5Rb1/1N1BQ3/PPP3PP/R5K1 w - - 1 17",
    "2rqkb1r/ppp2p2/2npb1p1/1N1Nn2p/2P1PP2/8/PP2B1PP/R1BQK2R b KQ - 0 11",
    "r1bq1r1k/b1p1npp1/p2p3p/1p6/3PP3/1B2NN2/PP3PPP/R2Q1RK1 w - - 1 16",
    "3r1rk1/p5pp/bpp1pp2/8/q1PP1P2/b3P3/P2NQRPP/1R2B1K1 b - - 6 22",
    "r1q2rk1/2p1bppp/2Pp4/p6b/Q1PNp3/4B3/PP1R1PPP/2K4R w - - 2 18",
    "4k2r/1pb2ppp/1p2p3/1R1p4/3P4/2r1PN2/P4PPP/1R4K1 b - - 3 22",
    "3q2k1/pb3p1p/4pbp1/2r5/PpN2N2/1P2P2P/5PP1/Q2R2K1 b - - 4 26",
    "6k1/6p1/6Pp/ppp5/3pn2P/1P3K2/1PP2P2/3N4 b - - 0 1",
    "3b4/5kp1/1p1p1p1p/pP1PpP1P/P1P1P3/3KN3/8/8 w - - 0 1",
    "2K5/p7/7P/5pR1/8/5k2/r7/8 w - - 0 1 moves g5g6 f3e3 g6g5 e3f3",
    "8/6pk/1p6/8/PP3p1p/5P2/4KP1q/3Q4 w - - 0 1",
    "7k/3p2pp/4q3/8/4Q3/5Kp1/P6b/8 w - - 0 1",
    "8/2p5/8/2kPKp1p/2p4P/2P5/3P4/8 w - - 0 1",
    "8/1p3pp1/7p/5P1P/2k3P1/8/2K2P2/8 w - - 0 1",
    "8/pp2r1k1/2p1p3/3pP2p/1P1P1P1P/P5KR/8/8 w - - 0 1",
    "8/3p4/p1bk3p/Pp6/1Kp1PpPp/2P2P1P/2P5/5B2 b - - 0 1",
    "5k2/7R/4P2p/5K2/p1r2P1p/8/8/8 b - - 0 1",
    "6k1/6p1/P6p/r1N5/5p2/7P/1b3PP1/4R1K1 w - - 0 1",
    "1r3k2/4q3/2Pp3b/3Bp3/2Q2p2/1p1P2P1/1P2KP2/3N4 w - - 0 1",
    "6k1/4pp1p/3p2p1/P1pPb3/R7/1r2P1PP/3B1P2/6K1 w - - 0 1",
    "8/3p3B/5p2/5P2/p7/PP5b/k7/6K1 w - - 0 1",
    "5rk1/q6p/2p3bR/1pPp1rP1/1P1Pp3/P3B1Q1/1K3P2/R7 w - - 93 90",
    "4rrk1/1p1nq3/p7/2p1P1pp/3P2bp/3Q1Bn1/PPPB4/1K2R1NR w - - 40 21",
    "r3k2r/3nnpbp/q2pp1p1/p7/Pp1PPPP1/4BNN1/1P5P/R2Q1RK1 w kq - 0 16",
    "3Qb1k1/1r2ppb1/pN1n2q1/Pp1Pp1Pr/4P2p/4BP2/4B1R1/1R5K b - - 11 40",
    "4k3/3q1r2/1N2r1b1/3ppN2/2nPP3/1B1R2n1/2R1Q3/3K4 w - - 5 1",
    "1r6/1P4bk/3qr1p1/N6p/3pp2P/6R1/3Q1PP1/1R4K1 w - - 1 42",
    // Many pieces attacking each other.
    "k7/2n1n3/1nbNbn2/2NbRBn1/1nbRQR2/2NBRBN1/3N1N2/7K w - - 0 1",
    "K7/8/8/BNQNQNB1/N5N1/R1Q1q2r/n5n1/bnqnqnbk w - - 0 1",
    // Endgames with five, six and seven pieces.
    "8/8/8/8/5kp1/P7/8/1K1N4 w - - 0 1",
    "8/8/8/5N2/8/p7/8/2NK3k w - - 0 1",
    "8/3k4/8/8/8/4B3/4KB2/2B5 w - - 0 1",
    "8/8/1P6/5pr1/8/4R3/7k/2K5 w - - 0 1",
    "8/2p4P/8/kr6/6R1/8/8/1K6 w - - 0 1",
    "8/8/3P3k/8/1p6/8/1P6/1K3n2 b - - 0 1",
    "8/R7/2q5/8/6k1/8/1P5p/K6R w - - 0 124",
    // A mate to find, then two stalemates with no legal moves.
    "6k1/3b3r/1p1p4/p1n2p2/1PPNpP1q/P3Q1p1/1R1RB1P1/5K2 b - - 0 1",
    "r2r1n2/pp2bk2/2p1p2p/3q4/3PN1QP/2P3R1/P4PP1/5RK1 w - - 0 1",
    "8/8/8/8/8/6k1/6p1/6K1 w - -",
    "7k/7P/6K1/8/3B4/8/8/8 b - -",
];

/// The totals of one `bench` run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BenchResult {
    /// Positions visited, summed over all bench positions. This number is
    /// the same on every machine, so it shows whether the search changed.
    pub nodes: u64,
    /// Time taken, summed over all bench positions.
    pub time: Duration,
}

impl BenchResult {
    /// Speed: nodes divided by seconds (the time is floored to avoid a
    /// division by zero).
    pub fn nodes_per_second(&self) -> u64 {
        (self.nodes as f64 / self.time.as_secs_f64().max(1e-9)) as u64
    }
}

/// Runs every bench position to `depth` with the search settings in
/// `config`, writing one line per position and then the totals, in the
/// format of Stockfish's `bench`. The fingerprint is for the default
/// settings; `setoption` before `bench` shows what a setting changes.
pub fn bench(depth: u8, config: &EngineConfig, out: &mut impl Write) -> io::Result<BenchResult> {
    let mut nodes = 0;
    let mut rng = fastrand::Rng::with_seed(BENCH_SEED);
    let mut table = TranspositionTable::new(config.hash_megabytes);
    let start = Instant::now();
    for (i, line) in POSITIONS.iter().enumerate() {
        let (position, history) = parse_bench_line(line);
        if let Some(table) = table.as_mut() {
            table.clear(); // Each position from scratch, so counts repeat.
        }
        let count = search(&position, &history, depth, config, table.as_mut(), &mut rng).nodes;
        nodes += count;
        writeln!(
            out,
            "Position {:2}/{}: {count} nodes",
            i + 1,
            POSITIONS.len()
        )?;
    }
    let result = BenchResult {
        nodes,
        time: start.elapsed(),
    };
    writeln!(out)?;
    writeln!(out, "===========================")?;
    writeln!(out, "Total time (ms) : {}", result.time.as_millis())?;
    writeln!(out, "Nodes searched  : {}", result.nodes)?;
    writeln!(out, "Nodes/second    : {}", result.nodes_per_second())?;
    Ok(result)
}

/// One bench line: a FEN, optionally followed by `moves …`. Returns the
/// position and the keys of the positions the moves passed through, so a
/// line can set up a repetition.
fn parse_bench_line(line: &str) -> (crate::position::Position, Vec<u64>) {
    let (fen, moves) = match line.split_once(" moves ") {
        Some((fen, moves)) => (fen, moves.split_whitespace().map(String::from).collect()),
        None => (line, Vec::new()),
    };
    set_up(&StartingPosition::Fen(fen.to_string()), &moves)
        .unwrap_or_else(|e| panic!("bench position {line:?}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_position_is_valid() {
        for line in POSITIONS {
            parse_bench_line(line);
        }
    }

    #[test]
    fn stalemates_have_no_moves() {
        for line in &POSITIONS[47..] {
            let (position, _) = parse_bench_line(line);
            assert!(crate::movegen::legal_moves(&position).is_empty(), "{line}");
        }
    }

    #[test]
    fn node_count_is_fixed() {
        // The fingerprint at depth 1. Without quiescence, the number of
        // legal moves summed over all positions, since a depth-1 search
        // visits each move once. It changes only if a position or the
        // search does.
        let config = EngineConfig {
            quiescence: false,
            piece_square_tables: false,
            null_move: false,
            ..EngineConfig::default()
        };
        let mut out = Vec::new();
        let result = bench(1, &config, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.lines().count(), POSITIONS.len() + 5);
        assert!(text.contains(&format!("Nodes searched  : {}\n", result.nodes)));
        assert_eq!(result.nodes, EXPECTED_DEPTH_1_NODES);
        // With quiescence (the default), the captures after each move too.
        let result = bench(
            1,
            &EngineConfig {
                piece_square_tables: false,
                null_move: false,
                ..EngineConfig::default()
            },
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(result.nodes, EXPECTED_DEPTH_1_NODES_WITH_QUIESCENCE);
    }

    const EXPECTED_DEPTH_1_NODES: u64 = 1_380;
    const EXPECTED_DEPTH_1_NODES_WITH_QUIESCENCE: u64 = 4_015_949;

    /// Runs `bench` at `depth` with the given `Hash`, without quiescence
    /// search, and returns its nodes.
    fn bench_nodes(depth: u8, hash_megabytes: usize) -> u64 {
        let config = EngineConfig {
            hash_megabytes,
            quiescence: false,
            piece_square_tables: false,
            null_move: false,
            ..EngineConfig::default()
        };
        bench(depth, &config, &mut Vec::new()).unwrap().nodes
    }

    #[test]
    fn the_capture_generator_matches_filtering_on_bench_positions() {
        // Every position up to two moves below each bench position.
        for line in POSITIONS {
            let (position, _) = parse_bench_line(line);
            crate::movegen::assert_captures_match_filtering(&position, 2);
        }
    }

    #[test]
    fn the_table_changes_nothing_at_depth_two() {
        // At depth 2 the table can't help: only the positions one half-move
        // below the root are stored (the leaves below them aren't), and no
        // two root moves lead to the same position.
        assert_eq!(bench_nodes(2, 16), bench_nodes(2, 0));
    }

    #[test]
    fn bench_and_go_default_to_depth_6() {
        // D34: both default to 6 half-moves, so the reference node count
        // below is the one `drochess bench` prints.
        assert_eq!(DEFAULT_BENCH_DEPTH, 6);
        assert_eq!(crate::uci::DEFAULT_GO_DEPTH, 6);
    }

    #[test]
    #[ignore] // A few seconds in release; CI runs it (by hand: cargo test --release -- --ignored)
    fn without_a_table_the_count_is_that_of_iterative_deepening() {
        // `Hash` 0 searches exactly as before the table (S1.1), with the
        // move order of S2.1.
        assert_eq!(bench_nodes(5, 0), 5_441_159);
        assert_eq!(bench_nodes(DEFAULT_BENCH_DEPTH, 0), 26_349_738);
    }

    #[test]
    #[ignore] // A few seconds in release; CI runs it (by hand: cargo test --release -- --ignored)
    fn with_the_default_table_the_count_is_fixed() {
        // Clearing the table before each position makes the count repeat.
        // The depth 6 count is the reference number for `drochess bench`.
        // Without quiescence, as at S2.1.
        assert_eq!(bench_nodes(5, 16), 3_847_466);
        assert_eq!(bench_nodes(DEFAULT_BENCH_DEPTH, 16), 16_500_601);
        assert_eq!(bench_nodes(DEFAULT_BENCH_DEPTH, 16), 16_500_601);
    }

    #[test]
    #[ignore] // Tens of seconds in release; CI runs it (by hand: cargo test --release -- --ignored)
    fn with_quiescence_the_count_is_fixed() {
        // The depth 6 count with the default table is the reference number
        // for `drochess bench` (S2.2).
        let nodes = |hash_megabytes| {
            let config = EngineConfig {
                hash_megabytes,
                piece_square_tables: false,
                null_move: false,
                ..EngineConfig::default()
            };
            bench(DEFAULT_BENCH_DEPTH, &config, &mut Vec::new())
                .unwrap()
                .nodes
        };
        assert_eq!(nodes(16), 73_652_489);
        assert_eq!(nodes(0), 268_031_385);
    }

    #[test]
    #[ignore] // Tens of seconds in release; CI runs it (by hand: cargo test --release -- --ignored)
    fn with_piece_square_tables_the_count_is_fixed() {
        // The default settings from S3.1 to S6.1, without null-move pruning.
        let config = EngineConfig {
            null_move: false,
            ..EngineConfig::default()
        };
        let nodes = bench(DEFAULT_BENCH_DEPTH, &config, &mut Vec::new())
            .unwrap()
            .nodes;
        assert_eq!(nodes, 130_517_579);
    }

    #[test]
    #[ignore] // Tens of seconds in release; CI runs it (by hand: cargo test --release -- --ignored)
    fn with_null_move_pruning_the_count_is_fixed() {
        // The default settings since S6.1, and the reference number for
        // `drochess bench`.
        let config = EngineConfig::default();
        let nodes = bench(DEFAULT_BENCH_DEPTH, &config, &mut Vec::new())
            .unwrap()
            .nodes;
        assert_eq!(nodes, 123_483_763);
    }
}
