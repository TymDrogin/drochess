use std::io;
use std::process::ExitCode;

use drochess::config::EngineConfig;
use drochess::uci::bench::{bench, DEFAULT_BENCH_DEPTH};
use drochess::uci::{Command, Uci};

/// What the command line accepts, printed after a mistake.
const USAGE: &str = "\
usage:
  drochess                 read UCI and console commands from standard input
  drochess bench [depth]   run the speed test and exit
  drochess perft <depth>   count moves from the start position and exit";

/// The exit status of a command-line mistake, as in many Unix tools.
const USAGE_ERROR: u8 = 2;

/// The command line:
///
/// - `drochess` starts the UCI loop, for GUIs and the console;
/// - `drochess bench [depth]` runs the speed test and exits, as in Stockfish
///   and Ethereal;
/// - `drochess perft <depth>` prints the console's `perft <depth>` for the
///   start position (the count under each first move, the total and the
///   time) and exits.
///
/// Anything else prints a usage message to standard error and exits with
/// status 2, instead of silently waiting for UCI commands.
fn main() -> io::Result<ExitCode> {
    // Fill the magic attack tables before anything is timed.
    drochess::types::sliders::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {
            drochess::uci::run()?;
            Ok(ExitCode::SUCCESS)
        }
        Some("bench") => {
            let depth = match args.get(1) {
                Some(text) => text.parse().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidInput, format!("bad depth: {text}"))
                })?,
                None => DEFAULT_BENCH_DEPTH,
            };
            bench(depth, &EngineConfig::default(), &mut io::stdout().lock())?;
            Ok(ExitCode::SUCCESS)
        }
        Some("perft") => {
            let depth = match args.get(1) {
                Some(text) => match text.parse() {
                    Ok(depth) => depth,
                    Err(_) => return Ok(usage_error(&format!("bad depth: {text}"))),
                },
                None => return Ok(usage_error("perft needs a depth")),
            };
            Uci::default().execute(Command::Perft(depth), &mut io::stdout().lock())?;
            Ok(ExitCode::SUCCESS)
        }
        Some(word) => Ok(usage_error(&format!("unknown command: {word}"))),
    }
}

/// Prints `message` and the usage to standard error; returns the exit status.
fn usage_error(message: &str) -> ExitCode {
    eprintln!("drochess: {message}\n{USAGE}");
    ExitCode::from(USAGE_ERROR)
}
