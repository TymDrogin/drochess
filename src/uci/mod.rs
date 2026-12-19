//! The UCI protocol: the text interface that chess GUIs, lichess-bot and
//! match tools use to talk to the engine (D17).
//!
//! [`run`] reads standard input line by line. Each line is parsed into a
//! [`Command`] and executed by [`Uci`], which writes its answers to any
//! [`Write`] it was given, so tests can check the exact output without a
//! real stdin.
//!
//! `go` runs the search on its own thread (D37), so the main thread keeps
//! reading commands: `isready` is answered at once, `stop` and `quit` set
//! the flag that stops the search, and every other command first waits for
//! the search to end. Both threads write whole lines to the same output,
//! one at a time.

pub mod bench;
pub mod clock;
pub mod command;
mod debug;

use std::fmt::Display;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::config::{EngineConfig, OptionError};
use crate::eval::Score;
use crate::movegen::legal_moves;
use crate::position::{DEFAULT_FEN, Position};
use crate::search::tt::TranspositionTable;
use crate::search::{DepthInfo, Limits, MAX_DEPTH, mate_in, search, search_limited};
use crate::types::{Move, Side};

pub use command::{Command, GoArgs, StartingPosition, parse};

const ENGINE_NAME: &str = "drochess";
const ENGINE_AUTHOR: &str = "Tym Drogin";

/// The search depth of a `go` without `depth`, and of the engine's moves in
/// `play`: 6 half-moves (D34). With iterative deepening and the
/// transposition table, depth 6 takes about a tenth of a second a move on
/// the bench positions in a release build. A `go` with `nodes` or
/// `movetime` but no `depth` searches until its limit instead. Time
/// management is planned next (roadmap S4).
pub const DEFAULT_GO_DEPTH: u8 = 6;

/// Where the engine writes, shared by the main thread and the search
/// thread. Whoever writes holds the lock for whole lines, so lines never
/// mix.
type Output = Arc<Mutex<Box<dyn Write + Send>>>;

/// What the engine remembers between commands.
pub struct Uci {
    /// The current position, after the moves of the last `position` command.
    pub position: Position,
    /// The Zobrist keys of the game's positions before `position`, oldest
    /// first, so the search can see repetitions (D20).
    pub history: Vec<u64>,
    /// The settings changed by `setoption`.
    pub config: EngineConfig,
    /// Source of the random moves, seeded from `config.seed`. Lent to the
    /// search thread during a search, like `table`.
    pub rng: fastrand::Rng,
    /// The human's side while a `play` game is running.
    pub game: Option<Side>,
    /// The transposition table (D31), of `config.hash_megabytes` MB, or
    /// `None` with `Hash` 0. It is kept here, not in the search, so it
    /// lasts from one `go` to the next for the whole game: positions
    /// searched for one move often come up again on the next. `ucinewgame`
    /// and the `Clear Hash` button wipe it; `setoption name Hash` replaces
    /// it with an empty one of the new size.
    ///
    /// During a search the search thread owns it (D37): it is moved there
    /// at `go` and comes back when the search ends, so only one thread ever
    /// uses it, and it needs no lock.
    pub table: Option<TranspositionTable>,
    /// The flag that stops a search (D37): set by `stop` and `quit`, and
    /// checked by the search every 2,048 nodes.
    pub interrupt: Arc<AtomicBool>,
    /// Where the answers go.
    out: Output,
    /// The search running on its own thread, if any.
    search: Option<RunningSearch>,
}

/// A search running on its own thread.
struct RunningSearch {
    /// Gives back the table and the random number generator when the
    /// search ends.
    handle: JoinHandle<Returned>,
    /// `go infinite`: it answers only after `stop` or `quit`.
    infinite: bool,
}

/// What the search thread hands back when it ends.
struct Returned {
    table: Option<TranspositionTable>,
    rng: fastrand::Rng,
    /// The first error writing its output, if any.
    written: io::Result<()>,
}

/// Everything a search thread needs, copied from the engine at `go`.
struct SearchJob {
    position: Position,
    history: Vec<u64>,
    config: EngineConfig,
    limits: Limits,
    infinite: bool,
    /// When `go` came, for the `time` of the `info` lines.
    start: Instant,
}

impl Default for Uci {
    /// An engine that writes to standard output.
    fn default() -> Self {
        Self::new(io::stdout())
    }
}

impl Drop for Uci {
    /// Never leaves a search thread behind: stops it, lets it print its
    /// `bestmove`, and waits for it.
    fn drop(&mut self) {
        if !thread::panicking() {
            let _ = self.stop_search();
        }
    }
}

impl Uci {
    /// An engine that writes its answers to `out`.
    pub fn new(out: impl Write + Send + 'static) -> Self {
        Self {
            position: start_position(),
            history: Vec::new(),
            config: EngineConfig::default(),
            rng: new_rng(0),
            game: None,
            table: TranspositionTable::new(EngineConfig::default().hash_megabytes),
            interrupt: Arc::new(AtomicBool::new(false)),
            out: Arc::new(Mutex::new(Box::new(out))),
            search: None,
        }
    }

    /// Handles one line of input. During a `play` game, a line that is not
    /// a command is read as the human's move. Returns `false` on `quit`.
    pub fn handle_line(&mut self, line: &str) -> io::Result<bool> {
        match parse(line) {
            Some(command) => self.execute(command),
            None if self.game.is_some() && !line.trim().is_empty() => {
                self.end_search_before_command()?;
                let out = Arc::clone(&self.out);
                self.play_move(line.trim(), &mut *lock(&out))?;
                Ok(true)
            }
            None => Ok(true),
        }
    }

    /// Executes one command and writes the answer. Returns `false` when
    /// the engine should exit (`quit`).
    pub fn execute(&mut self, command: Command) -> io::Result<bool> {
        // The commands that don't wait for a running search (D37).
        match command {
            Command::IsReady => {
                say(&self.out, "readyok")?;
                return Ok(true);
            }
            Command::Stop => {
                self.stop_search()?;
                return Ok(true);
            }
            Command::Quit => {
                self.stop_search()?;
                return Ok(false);
            }
            _ => {}
        }
        self.end_search_before_command()?;
        if let Command::Go(args) = command {
            self.start_search(&args);
            return Ok(true);
        }
        // No search runs now, so this thread can hold the output for the
        // whole command.
        let out = Arc::clone(&self.out);
        let out = &mut *lock(&out);
        match command {
            Command::Uci => {
                writeln!(out, "id name {ENGINE_NAME} {}", env!("CARGO_PKG_VERSION"))?;
                writeln!(out, "id author {ENGINE_AUTHOR}")?;
                for option in EngineConfig::uci_options() {
                    writeln!(out, "{option}")?;
                }
                writeln!(out, "uciok")?;
            }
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
            // Handled above.
            Command::IsReady | Command::Stop | Command::Quit | Command::Go(_) => {}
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

    /// `go`: starts the search on its own thread (D37), with copies of the
    /// position, history and settings, and the table and random number
    /// generator moved there until it ends.
    fn start_search(&mut self, args: &GoArgs) {
        let start = Instant::now();
        // A `stop` from before this `go` must not end it. Cleared here,
        // before the thread starts, not on it: a `stop` sent right after
        // `go` would be lost if the thread cleared the flag after it was
        // set.
        self.interrupt.store(false, Ordering::Relaxed);
        let infinite = args.infinite;
        // The side to move's clock; `go infinite` ignores it.
        let (time, increment) = match self.position.side_to_move {
            Side::White => (args.wtime, args.winc),
            Side::Black => (args.btime, args.binc),
        };
        let budget = time.filter(|_| !infinite).map(|time| {
            let increment = increment.unwrap_or(0);
            clock::time_budget(
                time,
                increment,
                args.movestogo,
                self.config.move_overhead_ms,
            )
        });
        let max_depth = match args.depth {
            Some(depth) => depth,
            None if args.nodes.is_some()
                || args.movetime.is_some()
                || infinite
                || budget.is_some() =>
            {
                MAX_DEPTH
            }
            None => DEFAULT_GO_DEPTH,
        };
        // Computed once, at `go`. A time too large for the clock means no
        // deadline.
        let after = |time: Duration| start.checked_add(time);
        let movetime_deadline = args
            .movetime
            .and_then(|ms| after(Duration::from_millis(ms)));
        let clock_deadline = budget.and_then(|budget| after(budget.hard));
        let limits = Limits {
            max_depth: max_depth.max(1),
            max_nodes: args.nodes,
            // The first of the two to come, if any.
            deadline: movetime_deadline.into_iter().chain(clock_deadline).min(),
            soft_deadline: budget.and_then(|budget| after(budget.soft)),
        };
        self.prepare_table_for_move();
        let job = SearchJob {
            position: self.position,
            history: self.history.clone(),
            config: self.config.clone(),
            limits,
            infinite,
            start,
        };
        let mut table = self.table.take();
        // A stand-in until the search gives the real one back. Never used:
        // every command that needs it waits for the search first.
        let mut rng = std::mem::replace(&mut self.rng, fastrand::Rng::with_seed(0));
        let out = Arc::clone(&self.out);
        let interrupt = Arc::clone(&self.interrupt);
        let handle = thread::spawn(move || {
            let written = think(&job, table.as_mut(), &mut rng, &interrupt, &out);
            Returned {
                table,
                rng,
                written,
            }
        });
        self.search = Some(RunningSearch { handle, infinite });
    }

    /// Before a command that needs the engine to itself: waits for the
    /// search to end, or stops it first if it is `go infinite`, which
    /// would never end and leave the engine frozen (D37).
    fn end_search_before_command(&mut self) -> io::Result<()> {
        if self.search.as_ref().is_some_and(|search| search.infinite) {
            self.stop_search()
        } else {
            self.wait_for_search()
        }
    }

    /// `stop`: sets the flag, wakes the search thread in case a finished
    /// `go infinite` is waiting for it, and waits for its `bestmove`.
    fn stop_search(&mut self) -> io::Result<()> {
        if let Some(search) = &self.search {
            self.interrupt.store(true, Ordering::Relaxed);
            search.handle.thread().unpark();
        }
        self.wait_for_search()
    }

    /// Waits for the search thread to end and takes back the table and the
    /// random number generator. A panic on that thread is raised again
    /// here, so the engine never goes on with a lost table; an error
    /// writing its output is returned.
    fn wait_for_search(&mut self) -> io::Result<()> {
        let Some(search) = self.search.take() else {
            return Ok(());
        };
        let returned = search
            .handle
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        self.table = returned.table;
        self.rng = returned.rng;
        returned.written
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

/// The search thread's work: searches, writes an `info` line per finished
/// depth as soon as it is known, then `bestmove`. After `go infinite`,
/// UCI forbids `bestmove` before `stop` or `quit`, so a search that ends
/// first waits for the flag. Returns the first write error, after which
/// nothing more is written.
fn think(
    job: &SearchJob,
    table: Option<&mut TranspositionTable>,
    rng: &mut fastrand::Rng,
    interrupt: &AtomicBool,
    out: &Output,
) -> io::Result<()> {
    let mut written = Ok(());
    let result = search_limited(
        &job.position,
        &job.history,
        job.limits,
        &job.config,
        table,
        rng,
        interrupt,
        |info| {
            if written.is_ok() {
                written = say(out, info_line(info, job.start.elapsed()));
            }
        },
    );
    written?;
    if result.best_move.is_none() {
        // No legal move: depth 0 and the null move `0000`, as in Stockfish.
        say(
            out,
            format!("info depth 0 score {}", score_text(result.score)),
        )?;
    }
    // `stop` sets the flag, then wakes this thread; the loop also covers
    // the wake-ups `park` may have for no reason.
    while job.infinite && !interrupt.load(Ordering::Relaxed) {
        thread::park();
    }
    match result.best_move {
        Some(best) => say(out, format!("bestmove {}", best.to_uci())),
        None => say(out, "bestmove 0000"),
    }
}

/// Locks the output. A thread that panicked while holding it doesn't make
/// it unusable: the panic itself is raised by `wait_for_search`.
fn lock(out: &Output) -> MutexGuard<'_, Box<dyn Write + Send>> {
    out.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Writes one whole line and flushes it, holding the output meanwhile.
fn say(out: &Output, line: impl Display) -> io::Result<()> {
    let mut out = lock(out);
    writeln!(out, "{line}")?;
    out.flush()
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
    for line in io::stdin().lock().lines() {
        if !uci.handle_line(&line?)? {
            return Ok(());
        }
    }
    // The end of input is a `quit`: the search stops and answers first.
    uci.stop_search()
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

    /// An output both threads can write to, which a test can read.
    #[derive(Clone, Default)]
    pub(super) struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

    impl Write for SharedBuffer {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl SharedBuffer {
        /// Everything written so far.
        pub(super) fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }

        /// Waits until the output contains `part`, for at most 10 seconds:
        /// long only when something is broken.
        fn wait_for(&self, part: &str) {
            let start = Instant::now();
            while !self.text().contains(part) {
                assert!(start.elapsed() < Duration::from_secs(10), "no {part:?}");
                thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// A fresh engine writing to a buffer the test can read.
    fn engine() -> (Uci, SharedBuffer) {
        let buffer = SharedBuffer::default();
        (Uci::new(buffer.clone()), buffer)
    }

    /// Runs the lines through a fresh engine, waits for the last search to
    /// end, and returns the engine's state and output.
    pub(super) fn run_lines(lines: &[&str]) -> (Uci, String) {
        let (mut uci, buffer) = engine();
        for line in lines {
            if !uci.handle_line(line).unwrap() {
                break;
            }
        }
        uci.wait_for_search().unwrap();
        (uci, buffer.text())
    }

    /// How many `bestmove` lines `out` has.
    fn bestmove_count(out: &str) -> usize {
        out.lines().filter(|l| l.starts_with("bestmove ")).count()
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
                "option name NullMove type check default true",
                "option name Hash type spin default 16 min 0 max 1024",
                "option name Clear Hash type button",
                "option name KeepHash type check default true",
                "option name RandomTies type check default true",
                "option name Move Overhead type spin default 50 min 0 max 5000",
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
        assert!(
            legal_moves(&uci.position)
                .iter()
                .any(|m| m.to_uci() == best)
        );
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
        assert_eq!(uci.table.as_ref().unwrap().len(), 16 * 65_536);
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
        let (mut uci, buffer) = engine();
        uci.interrupt.store(true, Ordering::Relaxed);
        uci.handle_line("go depth 3").unwrap();
        uci.wait_for_search().unwrap();
        assert!(buffer.text().contains("info depth 3 "), "{}", buffer.text());
    }

    #[test]
    fn isready_is_answered_during_a_search() {
        // `bestmove` can't come before `stop`, so `readyok` must come first.
        let (uci, out) = run_lines(&["position startpos", "go infinite", "isready", "stop"]);
        let lines: Vec<&str> = out.lines().collect();
        let ready = lines.iter().position(|l| *l == "readyok").unwrap();
        let best = lines
            .iter()
            .position(|l| l.starts_with("bestmove "))
            .unwrap();
        assert!(ready < best, "{out}");
        assert_eq!(bestmove_count(&out), 1, "{out}");
        legal_bestmove(&uci.position, &out);
    }

    #[test]
    fn stop_gives_exactly_one_bestmove() {
        let (uci, out) = run_lines(&["position startpos", "go infinite", "stop"]);
        assert_eq!(bestmove_count(&out), 1, "{out}");
        legal_bestmove(&uci.position, &out);
        // After a search that has ended, or with none, `stop` prints nothing.
        let (_, out) = run_lines(&["go depth 2", "stop", "stop"]);
        assert_eq!(bestmove_count(&out), 1, "{out}");
        let (_, out) = run_lines(&["stop"]);
        assert_eq!(out, "");
    }

    #[test]
    fn the_table_comes_back_from_the_search_thread() {
        // The second search finds the first one's results in the table.
        let position = "position startpos moves e2e4 e7e5";
        let nodes = nodes_per_go(&[position, "go infinite", "stop", "go depth 4", "go depth 4"]);
        let (last, before) = (nodes[nodes.len() - 1], nodes[nodes.len() - 2]);
        assert!(last < before, "{nodes:?}");
        let (uci, _) = run_lines(&["go depth 3"]);
        assert!(!table_is_empty(&uci));
    }

    #[test]
    fn quit_and_the_end_of_input_stop_the_search() {
        // The search answers, the engine exits, and no thread is left: the
        // test would hang otherwise.
        let (_, out) = run_lines(&["go infinite", "quit", "isready"]);
        assert_eq!(bestmove_count(&out), 1, "{out}");
        assert!(!out.contains("readyok"), "{out}");
        // Dropping the engine, as at the end of input, does the same.
        let (mut uci, buffer) = engine();
        uci.handle_line("go infinite").unwrap();
        drop(uci);
        assert_eq!(bestmove_count(&buffer.text()), 1, "{}", buffer.text());
    }

    #[test]
    fn a_finished_go_infinite_waits_for_stop() {
        // A checkmated side has nothing to search; a depth-1 search ends at
        // once. Both hold `bestmove` back until `stop`.
        let cases = [
            (
                "position startpos moves f2f3 e7e5 g2g4 d8h4",
                "go infinite",
                "info depth 0 ",
            ),
            ("position startpos", "go infinite depth 1", "info depth 1 "),
        ];
        for (position, go, last_info) in cases {
            let (mut uci, buffer) = engine();
            uci.handle_line(position).unwrap();
            uci.handle_line(go).unwrap();
            buffer.wait_for(last_info);
            assert_eq!(bestmove_count(&buffer.text()), 0, "{go}: {}", buffer.text());
            uci.handle_line("stop").unwrap();
            assert_eq!(bestmove_count(&buffer.text()), 1, "{go}: {}", buffer.text());
        }
    }

    #[test]
    fn other_commands_wait_for_the_search_or_stop_an_infinite_one() {
        // A search with a limit ends on its own before `d` runs.
        let (_, out) = run_lines(&["position startpos", "go depth 3", "d"]);
        assert!(
            out.find("bestmove ").unwrap() < out.find("Fen: ").unwrap(),
            "{out}"
        );
        // `go infinite` would never end, so `d` stops it first (D37).
        let (_, out) = run_lines(&["position startpos", "go infinite", "d"]);
        assert!(
            out.find("bestmove ").unwrap() < out.find("Fen: ").unwrap(),
            "{out}"
        );
        let (_, out) = run_lines(&["go infinite", "go depth 1"]);
        assert_eq!(bestmove_count(&out), 2, "{out}");
    }

    #[test]
    fn go_with_a_clock_plays_a_legal_move_in_time() {
        // 2 s each: the hard limit is (2000 - 50) / 4 = 487 ms. The `time`
        // of the last `info` line stays under it, with a generous margin
        // for a slow machine.
        let (uci, out) = run_lines(&["position startpos moves e2e4", "go wtime 2000 btime 2000"]);
        legal_bestmove(&uci.position, &out);
        let last_info = out.lines().rev().nth(1).unwrap();
        assert!(field(last_info, "time") < 487 + 1_000, "{out}");
        // Black's clock counts here; White's is ignored.
        let (uci, out) = run_lines(&[
            "position startpos moves e2e4",
            "go wtime 1 btime 2000 binc 50",
        ]);
        legal_bestmove(&uci.position, &out);
        assert!(out.contains("info depth 2 "), "{out}");
    }

    #[test]
    fn a_nearly_empty_clock_still_plays_a_legal_move() {
        for go in ["go wtime 1 btime 1", "go wtime 0", "go wtime -20 winc 0"] {
            let (uci, out) = run_lines(&["position startpos", go]);
            legal_bestmove(&uci.position, &out);
        }
        // The overhead larger than the time left.
        let (uci, out) = run_lines(&[
            "setoption name Move Overhead value 5000",
            "position startpos",
            "go wtime 3000 btime 3000",
        ]);
        legal_bestmove(&uci.position, &out);
    }

    #[test]
    fn go_infinite_ignores_the_clock() {
        // A 1 ms clock would end the search at once; `infinite` waits for
        // `stop`, so `readyok` comes first.
        let (_, out) = run_lines(&[
            "position startpos",
            "go infinite wtime 1 btime 1",
            "isready",
            "stop",
        ]);
        let lines: Vec<&str> = out.lines().collect();
        let ready = lines.iter().position(|l| *l == "readyok").unwrap();
        let best = lines
            .iter()
            .position(|l| l.starts_with("bestmove "))
            .unwrap();
        assert!(ready < best, "{out}");
        assert_eq!(bestmove_count(&out), 1, "{out}");
    }
}
