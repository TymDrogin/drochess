//! The UCI protocol: the text interface that chess GUIs, lichess-bot and
//! match tools use to talk to the engine (D17).
//!
//! [`run`] reads standard input line by line. Each line is parsed into a
//! [`Command`] and executed by [`Uci`], which writes its answers to any
//! [`Write`], so tests can check the exact output without a real stdin.
//!
//! There is one thread for now. Once a search exists, it will run on its own
//! thread so that `stop` can interrupt it, as in Stockfish.

pub mod bench;
pub mod command;
mod debug;

use std::io::{self, BufRead, Write};

use crate::config::{EngineConfig, OptionError};
use crate::movegen::legal_moves;
use crate::position::{Position, DEFAULT_FEN};
use crate::types::{Move, Side};

pub use command::{parse, Command, StartingPosition};

const ENGINE_NAME: &str = "drochess";
const ENGINE_AUTHOR: &str = "Tym Drogin";

/// What the engine remembers between commands.
pub struct Uci {
    pub position: Position,
    pub config: EngineConfig,
    /// Source of the random moves, seeded from `config.seed`.
    pub rng: fastrand::Rng,
    /// The human's side while a `play` game is running.
    pub game: Option<Side>,
}

impl Default for Uci {
    fn default() -> Self {
        Self {
            position: start_position(),
            config: EngineConfig::default(),
            rng: new_rng(0),
            game: None,
        }
    }
}

impl Uci {
    /// Handles one line of input. During a `play` game, a line that is not
    /// a command is read as the human's move. Returns `false` on `quit`.
    pub fn handle_line(&mut self, line: &str, out: &mut impl Write) -> io::Result<bool> {
        match parse(line) {
            Some(command) => self.execute(command, out),
            None if self.game.is_some() && !line.trim().is_empty() => {
                self.play_move(line.trim(), out)?;
                Ok(true)
            }
            None => Ok(true),
        }
    }

    /// Executes one command and writes the answer to `out`. Returns `false`
    /// when the engine should exit (`quit`).
    pub fn execute(&mut self, command: Command, out: &mut impl Write) -> io::Result<bool> {
        match command {
            Command::Uci => {
                writeln!(out, "id name {ENGINE_NAME} {}", env!("CARGO_PKG_VERSION"))?;
                writeln!(out, "id author {ENGINE_AUTHOR}")?;
                for option in EngineConfig::uci_options() {
                    writeln!(out, "{option}")?;
                }
                writeln!(out, "uciok")?;
            }
            Command::IsReady => writeln!(out, "readyok")?,
            Command::UciNewGame => {
                self.position = start_position();
                self.game = None;
                // With a fixed seed, every game replays the same moves.
                self.rng = new_rng(self.config.seed);
            }
            Command::Position { start, moves } => match set_up(&start, &moves) {
                Ok(position) => {
                    self.position = position;
                    self.game = None;
                }
                Err(message) => writeln!(out, "info string {message}")?,
            },
            Command::SetOption { name, value } => {
                match self.config.set_option(&name, value.as_deref()) {
                    Ok(()) => self.rng = new_rng(self.config.seed),
                    Err(OptionError::NoSuchOption(name)) => {
                        writeln!(out, "info string No such option: {name}")?
                    }
                    Err(OptionError::InvalidValue { name, value }) => {
                        writeln!(out, "info string Invalid value for {name}: {value}")?
                    }
                }
            }
            Command::Go => {
                // The null move `0000` when there is no legal move.
                let best = self
                    .choose_move()
                    .map_or("0000".to_string(), |m| m.to_uci());
                writeln!(out, "bestmove {best}")?;
            }
            Command::Stop => {}
            Command::Quit => return Ok(false),
            Command::Display => self.display(out)?,
            Command::Perft(depth) => self.perft(depth, out)?,
            Command::Play(human) => self.start_game(human, out)?,
            Command::Bench(depth) => {
                bench::bench(depth.unwrap_or(bench::DEFAULT_BENCH_DEPTH), out)?;
            }
        }
        out.flush()?;
        Ok(true)
    }

    /// The engine's move in the current position, used by `go` and `play`:
    /// for now a legal move picked uniformly at random, or `None` when
    /// there is none. The search replaces it in a later milestone.
    fn choose_move(&mut self) -> Option<Move> {
        let moves = legal_moves(&self.position);
        if moves.is_empty() {
            return None;
        }
        Some(moves[self.rng.usize(..moves.len())])
    }
}

/// Reads UCI commands from standard input until `quit` or end of input.
pub fn run() -> io::Result<()> {
    let mut uci = Uci::default();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in io::stdin().lock().lines() {
        if !uci.handle_line(&line?, &mut out)? {
            break;
        }
    }
    Ok(())
}

/// A random number generator: from a fresh random seed when `seed` is 0,
/// otherwise from `seed`, so the same choices come out every time.
fn new_rng(seed: u64) -> fastrand::Rng {
    if seed == 0 {
        fastrand::Rng::new()
    } else {
        fastrand::Rng::with_seed(seed)
    }
}

fn start_position() -> Position {
    Position::from_fen(DEFAULT_FEN).expect("DEFAULT_FEN is valid")
}

/// Builds the position for a `position` command. All or nothing: on an
/// error the caller keeps the old position.
fn set_up(start: &StartingPosition, moves: &[String]) -> Result<Position, String> {
    let mut position = match start {
        StartingPosition::StartPos => start_position(),
        StartingPosition::Fen(fen) => {
            // Some tools send only the first four FEN fields; the move
            // counters then default to "0 1", as in Stockfish.
            let fen = if fen.split_whitespace().count() == 4 {
                format!("{fen} 0 1")
            } else {
                fen.clone()
            };
            Position::from_fen(&fen).map_err(|e| format!("Invalid FEN: {e}"))?
        }
    };
    for text in moves {
        // Matching against the legal moves, as Stockfish's `to_move` does,
        // finds the move's flags (capture, castling, en passant, promotion)
        // and guarantees that an illegal move is never played.
        let m = legal_moves(&position)
            .into_iter()
            .find(|m| m.to_uci() == *text)
            .ok_or_else(|| format!("Illegal move: {text}"))?;
        position = position.make_move(m);
    }
    Ok(position)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the lines through a fresh engine; returns its state and output.
    pub(super) fn run_lines(lines: &[&str]) -> (Uci, String) {
        let mut uci = Uci::default();
        let mut out = Vec::new();
        for line in lines {
            if !uci.handle_line(line, &mut out).unwrap() {
                break;
            }
        }
        (uci, String::from_utf8(out).unwrap())
    }

    #[test]
    fn uci_handshake() {
        let (_, out) = run_lines(&["uci", "isready"]);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(
            lines[0],
            format!("id name drochess {}", env!("CARGO_PKG_VERSION"))
        );
        assert!(lines[1].starts_with("id author "));
        assert_eq!(
            lines[2..],
            [
                "option name Seed type spin default 0 min 0 max 2147483647",
                "uciok",
                "readyok"
            ]
        );
    }

    #[test]
    fn position_startpos_moves() {
        let (uci, out) = run_lines(&["position startpos moves e2e4 c7c5 g1f3"]);
        assert_eq!(out, "");
        assert_eq!(
            uci.position.to_fen(),
            "rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2"
        );
    }

    #[test]
    fn position_fen_with_castling_promotion_and_en_passant() {
        let (uci, _) = run_lines(&[
            "position fen r3k3/1P6/8/8/5p2/8/4P3/4K2R w Kq - 0 1 moves e1g1 a8a7 e2e4 f4e3 b7b8q",
        ]);
        assert_eq!(uci.position.to_fen(), "1Q2k3/r7/8/8/8/4p3/8/5RK1 b - - 0 3");
    }

    #[test]
    fn four_field_fen_is_accepted() {
        let (uci, out) = run_lines(&["position fen 8/8/8/8/8/8/8/K6k w - -"]);
        assert_eq!(out, "");
        assert_eq!(uci.position.to_fen(), "8/8/8/8/8/8/8/K6k w - - 0 1");
    }

    #[test]
    fn illegal_move_keeps_the_old_position() {
        let (uci, out) = run_lines(&[
            "position startpos moves e2e4",
            "position startpos moves e2e4 e7e5 e1e2 e8e7 e2e5",
        ]);
        assert_eq!(out, "info string Illegal move: e2e5\n");
        assert_eq!(
            uci.position.to_fen(),
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"
        );
    }

    #[test]
    fn invalid_fen_keeps_the_old_position() {
        let (uci, out) = run_lines(&["position fen nonsense"]);
        assert!(out.starts_with("info string Invalid FEN"));
        assert_eq!(uci.position.to_fen(), DEFAULT_FEN);
    }

    #[test]
    fn ucinewgame_resets_the_position() {
        let (uci, _) = run_lines(&["position startpos moves e2e4", "ucinewgame"]);
        assert_eq!(uci.position.to_fen(), DEFAULT_FEN);
    }

    #[test]
    fn unknown_option_is_reported() {
        let (_, out) = run_lines(&["setoption name Hash value 16"]);
        assert_eq!(out, "info string No such option: Hash\n");
    }

    #[test]
    fn go_plays_a_legal_move() {
        let (uci, out) = run_lines(&["position startpos", "go depth 1"]);
        let best = out.trim().strip_prefix("bestmove ").unwrap();
        assert!(legal_moves(&uci.position)
            .iter()
            .any(|m| m.to_uci() == best));
    }

    #[test]
    fn go_without_legal_moves_sends_the_null_move() {
        // Fool's mate: White is checkmated.
        let (_, out) = run_lines(&["position startpos moves f2f3 e7e5 g2g4 d8h4", "go"]);
        assert_eq!(out, "bestmove 0000\n");
    }

    #[test]
    fn quit_stops_reading() {
        let (_, out) = run_lines(&["quit", "isready"]);
        assert_eq!(out, "");
    }

    /// Bestmoves from many `go`s in the start position.
    fn bestmoves(lines: &[&str], gos: usize) -> Vec<String> {
        let mut all: Vec<&str> = lines.to_vec();
        all.extend(std::iter::repeat_n("go", gos));
        let (_, out) = run_lines(&all);
        out.lines()
            .filter_map(|l| l.strip_prefix("bestmove "))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn go_picks_random_legal_moves() {
        let moves = bestmoves(&[], 200);
        let legal: Vec<String> = legal_moves(&start_position())
            .iter()
            .map(|m| m.to_uci())
            .collect();
        assert!(moves.iter().all(|m| legal.contains(m)));
        let mut distinct = moves.clone();
        distinct.sort();
        distinct.dedup();
        // 200 picks from 20 moves: all 20 show up unless the generator is
        // broken (each one is missed with probability (19/20)^200 ≈ 0.00004%).
        assert_eq!(distinct.len(), 20);
    }

    #[test]
    fn a_fixed_seed_replays_the_same_moves() {
        let first = bestmoves(&["setoption name Seed value 42"], 10);
        let again = bestmoves(&["setoption name Seed value 42"], 10);
        assert_eq!(first, again);
        // ucinewgame restarts the sequence from the seed.
        let after_new_game = bestmoves(&["setoption name Seed value 42", "go", "ucinewgame"], 10);
        assert_eq!(after_new_game[1..], first[..]);
    }

    #[test]
    fn invalid_seed_is_reported() {
        let (_, out) = run_lines(&["setoption name Seed value x"]);
        assert_eq!(
            out,
            "info string Invalid value for Seed: x
"
        );
    }
}
