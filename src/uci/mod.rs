//! The UCI protocol: the text interface that chess GUIs, lichess-bot and
//! match tools use to talk to the engine (D17).
//!
//! [`run`] reads standard input line by line. Each line is parsed into a
//! [`Command`] and executed by [`Uci`], which writes its answers to any
//! [`Write`], so tests can check the exact output without a real stdin.
//!
//! There is one thread for now. The search can already stop early, at a
//! node or time limit or when a shared flag is set (D37); in roadmap S4
//! step 2 it moves to its own thread, and `stop` will set that flag.

pub mod bench;
pub mod command;
mod debug;

use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::config::{EngineConfig, OptionError};
use crate::eval::Score;
use crate::movegen::legal_moves;
use crate::position::{Position, DEFAULT_FEN};
use crate::search::tt::TranspositionTable;
use crate::search::{mate_in, search, search_limited, DepthInfo, Limits, MAX_DEPTH};
use crate::types::{Move, Side};

pub use command::{parse, Command, StartingPosition};

const ENGINE_NAME: &str = "drochess";
const ENGINE_AUTHOR: &str = "Tym Drogin";

/// The search depth of a `go` without `depth`, and of the engine's moves in
/// `play`: 6 half-moves (D34). With iterative deepening and the
/// transposition table, depth 6 takes about a tenth of a second a move on
/// the bench positions in a release build. A `go` with `nodes` or
/// `movetime` but no `depth` searches until its limit instead. Time
/// management is planned next (roadmap S4).
pub const DEFAULT_GO_DEPTH: u8 = 6;

/// What the engine remembers between commands.
pub struct Uci {
    /// The current position, after the moves of the last `position` command.
    pub position: Position,
    /// The Zobrist keys of the game's positions before `position`, oldest
    /// first, so the search can see repetitions (D20).
    pub history: Vec<u64>,
    /// The settings changed by `setoption`.
    pub config: EngineConfig,
    /// Source of the random moves, seeded from `config.seed`.
    pub rng: fastrand::Rng,
    /// The human's side while a `play` game is running.
    pub game: Option<Side>,
    /// The transposition table (D31), of `config.hash_megabytes` MB, or
    /// `None` with `Hash` 0. It is kept here, not in the search, so it
    /// lasts from one `go` to the next for the whole game: positions
    /// searched for one move often come up again on the next. `ucinewgame`
    /// and the `Clear Hash` button wipe it; `setoption name Hash` replaces
    /// it with an empty one of the new size.
    pub table: Option<TranspositionTable>,
    /// The flag that stops a search (D37), lent to each search. Nothing
    /// sets it yet: in roadmap S4 step 2, `stop` and `quit` will, from the
    /// thread that reads commands while the search runs on its own.
    pub interrupt: Arc<AtomicBool>,
}

impl Default for Uci {
    fn default() -> Self {
        Self {
            position: start_position(),
            history: Vec::new(),
            config: EngineConfig::default(),
            rng: new_rng(0),
            game: None,
            table: TranspositionTable::new(EngineConfig::default().hash_megabytes),
            interrupt: Arc::new(AtomicBool::new(false)),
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
                self.history.clear();
                self.game = None;
                // With a fixed seed, every game replays the same moves.
                self.rng = new_rng(self.config.seed);
                // What was learned in the last game is of little use in
                // the next, and wiping it makes games replayable.
                self.clear_table();
            }
            Command::Position { start, moves } => match set_up(&start, &moves) {
                Ok((position, history)) => {
                    self.position = position;
                    self.history = history;
                    self.game = None;
                }
                Err(message) => writeln!(out, "info string {message}")?,
            },
            Command::SetOption { name, value } => {
                match self.config.set_option(&name, value.as_deref()) {
                    Ok(()) => {
                        self.rng = new_rng(self.config.seed);
                        match name.to_ascii_lowercase().as_str() {
                            "hash" => {
                                // Free the old table before making the new one,
                                // so the two are never in memory together.
                                self.table = None;
                                self.table = TranspositionTable::new(self.config.hash_megabytes);
                            }
                            "clear hash" => self.clear_table(),
                            _ => {}
                        }
                    }
                    Err(OptionError::NoSuchOption(name)) => {
                        writeln!(out, "info string No such option: {name}")?
                    }
                    Err(OptionError::InvalidValue { name, value }) => {
                        writeln!(out, "info string Invalid value for {name}: {value}")?
                    }
                }
            }
            Command::Go {
                depth,
                nodes,
                movetime,
            } => {
                let start = Instant::now();
                // A `stop` from before this `go` must not end it. In step 2,
                // clear the flag here, before the search thread starts, not
                // on that thread: a `stop` sent right after `go` would be
                // lost if the thread cleared it after it was set.
                self.interrupt.store(false, Ordering::Relaxed);
                let max_depth = match (depth, nodes, movetime) {
                    (Some(depth), _, _) => depth,
                    (None, None, None) => DEFAULT_GO_DEPTH,
                    _ => MAX_DEPTH, // Until the node or time limit.
                };
                let limits = Limits {
                    max_depth: max_depth.max(1),
                    max_nodes: nodes,
                    // Computed once, at `go`. A `movetime` too large for
                    // the clock means no deadline.
                    deadline: movetime.and_then(|ms| start.checked_add(Duration::from_millis(ms))),
                };
                self.prepare_table_for_move();
                // One `info` line per finished depth, written as soon as
                // it is known; the first write error is kept and returned.
                let mut written = Ok(());
                let result = search_limited(
                    &self.position,
                    &self.history,
                    limits,
                    &self.config,
                    self.table.as_mut(),
                    &mut self.rng,
                    &self.interrupt,
                    |info| {
                        if written.is_ok() {
                            written = writeln!(out, "{}", info_line(info, start.elapsed()))
                                .and_then(|()| out.flush());
                        }
                    },
                );
                written?;
                let Some(best) = result.best_move else {
                    // No legal move: depth 0 and the null move `0000`, as
                    // in Stockfish.
                    writeln!(out, "info depth 0 score {}", score_text(result.score))?;
                    writeln!(out, "bestmove 0000")?;
                    out.flush()?;
                    return Ok(true);
                };
                writeln!(out, "bestmove {}", best.to_uci())?;
            }
            Command::Stop => {}
            Command::Quit => return Ok(false),
            Command::Display => self.display(out)?,
            Command::Perft(depth) => self.perft(depth, out)?,
            Command::Play(human) => self.start_game(human, out)?,
            Command::Bench(depth) => {
                bench::bench(
                    depth.unwrap_or(bench::DEFAULT_BENCH_DEPTH),
                    &self.config,
                    out,
                )?;
            }
        }
        out.flush()?;
        Ok(true)
    }

    /// The engine's move in `play` games: a search at the default depth,
    /// or `None` when there is no legal move.
    fn choose_move(&mut self) -> Option<Move> {
        self.prepare_table_for_move();
        search(
            &self.position,
            &self.history,
            DEFAULT_GO_DEPTH,
            &self.config,
            self.table.as_mut(),
            &mut self.rng,
        )
        .best_move
    }

    /// Empties the transposition table, if there is one.
    fn clear_table(&mut self) {
        if let Some(table) = self.table.as_mut() {
            table.clear();
        }
    }

    /// Before searching a move: with `KeepHash` off, wipes the table so the
    /// move is searched as if it were the first of the game.
    fn prepare_table_for_move(&mut self) {
        if !self.config.keep_hash {
            self.clear_table();
        }
    }
}

/// The UCI `info` line a GUI shows while the engine thinks, one per
/// finished depth: the depth, the score, the nodes and the time in
/// milliseconds since `go`, nodes per second, and the principal variation
/// (the line the engine expects both sides to play).
fn info_line(info: &DepthInfo, time: Duration) -> String {
    let nps = (info.nodes as f64 / time.as_secs_f64().max(1e-9)) as u64;
    let pv: Vec<String> = info.pv.iter().map(|m| m.to_uci()).collect();
    format!(
        "info depth {} score {} nodes {} time {} nps {nps} pv {}",
        info.depth,
        score_text(info.score),
        info.nodes,
        time.as_millis(),
        pv.join(" ")
    )
}

/// A score as UCI writes it: mates in moves (`mate 2`, or `mate -2` when
/// being mated), other scores in centipawns (`cp 35`).
fn score_text(score: Score) -> String {
    match mate_in(score) {
        Some(moves) => format!("mate {moves}"),
        None => format!("cp {score}"),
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

/// Builds the position for a `position` command, with the keys of the
/// positions before it. All or nothing: on an error the caller keeps the old
/// position.
fn set_up(start: &StartingPosition, moves: &[String]) -> Result<(Position, Vec<u64>), String> {
    let mut history = Vec::with_capacity(moves.len());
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
        history.push(position.zobrist_key);
        position = position.make_move(m);
    }
    Ok((position, history))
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
                "option name AlphaBeta type check default true",
                "option name Quiescence type check default true",
                "option name PieceSquareTables type check default true",
                "option name Hash type spin default 16 min 0 max 1024",
                "option name Clear Hash type button",
                "option name KeepHash type check default true",
                "option name RandomTies type check default true",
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
        let (_, out) = run_lines(&["setoption name Contempt value 16"]);
        assert_eq!(out, "info string No such option: Contempt\n");
    }

    #[test]
    fn go_plays_a_legal_move() {
        let (uci, out) = run_lines(&["position startpos", "go depth 1"]);
        let best = out
            .lines()
            .last()
            .unwrap()
            .strip_prefix("bestmove ")
            .unwrap();
        assert!(legal_moves(&uci.position)
            .iter()
            .any(|m| m.to_uci() == best));
    }

    #[test]
    fn go_without_legal_moves_sends_the_null_move() {
        // Fool's mate: White is checkmated.
        let (_, out) = run_lines(&["position startpos moves f2f3 e7e5 g2g4 d8h4", "go"]);
        assert_eq!(out, "info depth 0 score mate 0\nbestmove 0000\n");
    }

    #[test]
    fn go_reports_depth_score_and_nodes() {
        let (_, out) = run_lines(&[
            "position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
            "go depth 2",
        ]);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 3, "{out}");
        // Depth 1 sees no mate yet; depth 2 finds Ra8#.
        assert!(lines[0].starts_with("info depth 1 score cp "), "{out}");
        assert!(
            lines[1].starts_with("info depth 2 score mate 1 nodes "),
            "{out}"
        );
        assert!(lines[1].ends_with(" pv a1a8"), "{out}");
        assert_eq!(lines[2], "bestmove a1a8");
    }

    /// The number after `name` in an `info` line.
    fn field(line: &str, name: &str) -> u64 {
        let mut words = line.split_whitespace();
        words.find(|w| *w == name).unwrap();
        words.next().unwrap().parse().unwrap()
    }

    #[test]
    fn go_reports_every_depth_and_the_planned_line() {
        let (uci, out) = run_lines(&["position startpos moves e2e4 e7e5", "go depth 4"]);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 5, "{out}");
        for (i, line) in lines[..4].iter().enumerate() {
            assert_eq!(field(line, "depth"), i as u64 + 1, "{line}");
        }
        // Nodes and time count from `go`, so they never go down.
        for pair in lines[..4].windows(2) {
            assert!(field(pair[0], "nodes") < field(pair[1], "nodes"), "{out}");
            assert!(field(pair[0], "time") <= field(pair[1], "time"), "{out}");
        }
        // The last line's planned line starts with the move played, and
        // every move in it is legal in turn. It can be shorter than the
        // depth when a transposition-table hit ended it early.
        let pv: Vec<&str> = lines[3].split(" pv ").nth(1).unwrap().split(' ').collect();
        assert!((1..=4).contains(&pv.len()), "{out}");
        assert_eq!(lines[4], format!("bestmove {}", pv[0]));
        let mut position = uci.position;
        for text in pv {
            let m = legal_moves(&position)
                .into_iter()
                .find(|m| m.to_uci() == text)
                .unwrap_or_else(|| panic!("illegal pv move {text}: {out}"));
            position = position.make_move(m);
        }
    }

    #[test]
    fn go_takes_a_hanging_queen() {
        let (_, out) = run_lines(&["position fen 4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", "go"]);
        assert!(out.ends_with("bestmove d1d5\n"), "{out}");
    }

    #[test]
    fn quit_stops_reading() {
        let (_, out) = run_lines(&["quit", "isready"]);
        assert_eq!(out, "");
    }

    /// Bestmoves from many `go`s in the start position, where every move
    /// scores 0 at depth 1, so each `go` picks one of the 20 at random.
    fn bestmoves(lines: &[&str], gos: usize) -> Vec<String> {
        let mut all: Vec<&str> = lines.to_vec();
        all.extend(std::iter::repeat_n("go depth 1", gos));
        let (_, out) = run_lines(&all);
        out.lines()
            .filter_map(|l| l.strip_prefix("bestmove "))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn go_picks_randomly_among_equal_moves() {
        // Material only: with the piece-square tables the moves differ.
        let moves = bestmoves(&["setoption name PieceSquareTables value false"], 200);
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
        let after_new_game = bestmoves(
            &["setoption name Seed value 42", "go depth 1", "ucinewgame"],
            10,
        );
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

    /// Whether the engine's transposition table holds anything.
    fn table_is_empty(uci: &Uci) -> bool {
        let table = uci.table.as_ref().unwrap();
        let key = uci.position.zobrist_key;
        // The root isn't stored, but the positions after its moves are.
        table.probe(key).is_none()
            && legal_moves(&uci.position)
                .iter()
                .all(|&m| table.probe(uci.position.make_move(m).zobrist_key).is_none())
    }

    #[test]
    fn the_table_is_16_megabytes_by_default() {
        let (uci, _) = run_lines(&[]);
        assert_eq!(uci.table.unwrap().len(), 16 * 65_536);
    }

    #[test]
    fn go_fills_the_table_and_ucinewgame_clears_it() {
        let (uci, _) = run_lines(&["position startpos", "go depth 3"]);
        assert!(!table_is_empty(&uci));
        let (uci, _) = run_lines(&["position startpos", "go depth 3", "ucinewgame"]);
        assert!(table_is_empty(&uci));
    }

    #[test]
    fn the_clear_hash_button_clears_the_table() {
        let (uci, out) = run_lines(&["go depth 3", "setoption name Clear Hash"]);
        assert_eq!(
            out.lines().last().unwrap().split(' ').next(),
            Some("bestmove")
        );
        assert!(table_is_empty(&uci));
    }

    #[test]
    fn setting_hash_makes_a_new_table() {
        let (uci, _) = run_lines(&["go depth 3", "setoption name Hash value 2"]);
        assert_eq!(uci.table.as_ref().unwrap().len(), 2 * 65_536);
        assert!(table_is_empty(&uci));
        let (uci, out) = run_lines(&["setoption name Hash value 0", "go depth 3"]);
        assert!(uci.table.is_none());
        assert!(out.contains("bestmove "), "{out}");
    }

    /// The node counts of the last `info` line of each `go`.
    fn nodes_per_go(lines: &[&str]) -> Vec<u64> {
        let (_, out) = run_lines(lines);
        let info: Vec<&str> = out.lines().filter(|l| l.starts_with("info")).collect();
        let mut last_lines: Vec<u64> = Vec::new();
        for pair in info.windows(2) {
            if field(pair[1], "depth") <= field(pair[0], "depth") {
                last_lines.push(field(pair[0], "nodes"));
            }
        }
        last_lines.push(field(info.last().unwrap(), "nodes"));
        last_lines
    }

    #[test]
    fn keep_hash_keeps_what_the_last_move_learned() {
        let position = "position startpos moves e2e4 e7e5";
        // Kept: the second search finds most of the first's work stored.
        let kept = nodes_per_go(&[position, "go depth 4", "go depth 4"]);
        assert!(kept[1] < kept[0], "{kept:?}");
        // Not kept: each search starts from an empty table.
        let wiped = nodes_per_go(&[
            "setoption name KeepHash value false",
            position,
            "go depth 4",
            "go depth 4",
        ]);
        assert_eq!(wiped[0], wiped[1]);
        assert_eq!(wiped[0], kept[0]);
    }

    #[test]
    fn without_random_ties_the_first_equal_move_is_played() {
        // With the piece-square tables off, every move scores 0 at depth 1
        // in the start position, so the first in generation order is
        // played every time.
        let first = legal_moves(&start_position())[0].to_uci();
        let moves = bestmoves(
            &[
                "setoption name PieceSquareTables value false",
                "setoption name RandomTies value false",
            ],
            20,
        );
        assert!(moves.iter().all(|m| *m == first), "{moves:?}");
    }

    /// The move of the `bestmove` line that ends `out`, checked to be
    /// legal in `position`.
    fn legal_bestmove(position: &Position, out: &str) -> String {
        let best = out
            .lines()
            .last()
            .unwrap()
            .strip_prefix("bestmove ")
            .unwrap();
        assert!(
            legal_moves(position).iter().any(|m| m.to_uci() == best),
            "{out}"
        );
        best.to_string()
    }

    #[test]
    fn go_nodes_and_go_movetime_play_a_legal_move() {
        for go in [
            "go nodes 20000",
            "go movetime 50",
            "go nodes 5000 movetime 10000",
        ] {
            let (uci, out) = run_lines(&["position startpos moves e2e4 e7e5", go]);
            legal_bestmove(&uci.position, &out);
            assert!(out.starts_with("info depth 1 "), "{go}: {out}");
        }
    }

    #[test]
    fn the_smallest_limits_still_play_a_legal_move() {
        // One node can't finish depth 1: no `info` line, just a move.
        let (uci, out) = run_lines(&["position startpos", "go nodes 1"]);
        legal_bestmove(&uci.position, &out);
        assert_eq!(out.lines().count(), 1, "{out}");
        let (uci, out) = run_lines(&["position startpos", "go movetime 0"]);
        legal_bestmove(&uci.position, &out);
    }

    #[test]
    fn the_first_limit_reached_wins() {
        // The depth comes first.
        let (_, out) = run_lines(&["position startpos", "go depth 2 nodes 100000000"]);
        let last_info = out.lines().rev().nth(1).unwrap();
        assert_eq!(field(last_info, "depth"), 2, "{out}");
        // The node limit comes first: the search stops before depth 30.
        let (uci, out) = run_lines(&["position startpos", "go depth 30 nodes 3000"]);
        legal_bestmove(&uci.position, &out);
        let last_info = out.lines().rev().nth(1).unwrap();
        assert!(field(last_info, "depth") < 30, "{out}");
        assert!(field(last_info, "nodes") <= 3000, "{out}");
    }

    #[test]
    fn a_node_limit_without_depth_searches_past_the_default_depth() {
        let (_, out) = run_lines(&[
            "position fen 4k3/8/8/8/8/8/8/3QK3 w - - 0 1",
            "go nodes 2000000",
        ]);
        let deepest = out
            .lines()
            .filter(|l| l.starts_with("info"))
            .map(|l| field(l, "depth"))
            .max();
        assert!(deepest.unwrap() > u64::from(DEFAULT_GO_DEPTH), "{out}");
    }

    #[test]
    fn go_clears_a_stale_interrupt() {
        // A flag left set (in step 2, by a `stop` after the last search
        // ended) must not cut the next search short.
        let mut uci = Uci::default();
        uci.interrupt.store(true, Ordering::Relaxed);
        let mut out = Vec::new();
        uci.handle_line("go depth 3", &mut out).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("info depth 3 "), "{out}");
    }
}
