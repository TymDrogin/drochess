//! # Drochess
//!
//! A chess engine written in Rust. It speaks the UCI protocol, so any chess
//! GUI (or lichess-bot) can play against it.
//!
//! ## How the modules fit together
//!
//! Each module only uses the ones before it:
//!
//! ```text
//! types → position → movegen → eval → search → uci
//! ```
//!
//! | module | what it does |
//! |--------|--------------|
//! | [`types`] | the vocabulary: [`Square`](types::Square), [`Bitboard`](types::Bitboard), [`Move`](types::Move), pieces, board geometry and precomputed attack tables |
//! | [`position`] | a whole game state: the pieces, side to move, castling rights, en passant square, move counters and Zobrist hash; FEN in and out; [`make_move`](position::Position::make_move) |
//! | [`movegen`] | every legal move in a position, the captures-only generator quiescence search uses, the check test, and perft |
//! | [`eval`] | how good a position looks without looking ahead (material and piece-square tables) |
//! | [`search`] | looks ahead, to a depth or until a node or time limit, with alpha-beta, a transposition table, MVV-LVA move ordering and quiescence search to pick a move |
//! | [`uci`] | the text protocol: reads commands, runs them, prints answers, runs the search on its own thread and budgets the clock; also `bench` |
//! | [`config`] | the settings a GUI can change with `setoption` |
//!
//! ## Example
//!
//! ```
//! use drochess::movegen::{legal_moves, perft};
//! use drochess::position::{Position, DEFAULT_FEN};
//!
//! let start = Position::from_fen(DEFAULT_FEN).unwrap();
//! assert_eq!(legal_moves(&start).len(), 20);
//! assert_eq!(perft(&start, 3), 8_902);
//! ```
//!
//! The design choices behind all this (D1 to D37) are in `docs/DECISIONS.md`
//! in the repository.

// Every public item must have a `///` description. CI runs clippy with
// `-D warnings`, so a missing one fails the build.
#![warn(missing_docs)]

pub mod config;
pub mod eval;
pub mod movegen;
pub mod position;
pub mod search;
pub mod types;
pub mod uci;
