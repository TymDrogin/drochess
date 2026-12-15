use std::io;

use drochess::config::EngineConfig;
use drochess::uci::bench::{bench, DEFAULT_BENCH_DEPTH};

/// `drochess` starts the UCI loop; `drochess bench [depth]` runs the speed
/// test and exits, as in Stockfish and Ethereal.
fn main() -> io::Result<()> {
    // Fill the magic attack tables before anything is timed.
    drochess::types::sliders::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("bench") => {
            let depth = match args.get(1) {
                Some(text) => text.parse().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidInput, format!("bad depth: {text}"))
                })?,
                None => DEFAULT_BENCH_DEPTH,
            };
            bench(depth, &EngineConfig::default(), &mut io::stdout().lock())?;
            Ok(())
        }
        _ => drochess::uci::run(),
    }
}
