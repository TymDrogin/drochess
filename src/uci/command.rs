//! Turning one line of UCI input into a [`Command`]. Parsing is a pure
//! function, kept apart from executing, so it can be tested on strings.

use std::str::FromStr;

use crate::types::Side;

/// The start of a `position` command: which position the moves start from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartingPosition {
    /// `startpos`: the standard starting position.
    StartPos,
    /// The FEN text as sent, checked later by `Position::from_fen`.
    Fen(String),
}

/// The arguments of `go`. The search stops at the first limit reached;
/// after `infinite` it answers only once `stop` or `quit` comes, and the
/// clock is ignored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoArgs {
    /// `depth N`: how many half-moves deep to search.
    pub depth: Option<u8>,
    /// `nodes N`: how many nodes to search.
    pub nodes: Option<u64>,
    /// `movetime MS`: how long to search, in milliseconds.
    pub movetime: Option<u64>,
    /// `infinite`: search until `stop`.
    pub infinite: bool,
    /// `wtime MS`: White's time left, in milliseconds.
    pub wtime: Option<u64>,
    /// `btime MS`: Black's time left.
    pub btime: Option<u64>,
    /// `winc MS`: White's increment per move.
    pub winc: Option<u64>,
    /// `binc MS`: Black's increment per move.
    pub binc: Option<u64>,
    /// `movestogo N`: moves left until the next time control.
    pub movestogo: Option<u64>,
}

/// One line of UCI input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `uci`: the GUI asks the engine to identify itself and list its options.
    Uci,
    /// `isready`: the GUI waits for `readyok` before going on.
    IsReady,
    /// `ucinewgame`: the next position is from a new game.
    UciNewGame,
    /// `position startpos|fen <fen> [moves <m1> <m2> …]`. Moves are kept as
    /// text and checked against the legal moves when they are played.
    Position {
        /// Where the moves start from.
        start: StartingPosition,
        /// The moves played since, in UCI notation (`e2e4`).
        moves: Vec<String>,
    },
    /// `setoption name <name> [value <value>]`. Both may contain spaces.
    SetOption {
        /// The option's name.
        name: String,
        /// The new value; `None` for button options, which have none.
        value: Option<String>,
    },
    /// `go` with its arguments, in any order: see [`GoArgs`].
    Go(GoArgs),
    /// `stop`: end the search now; it answers with its `bestmove`.
    Stop,
    /// `quit`: exit the program.
    Quit,
    /// Debug: `d` shows the board, its FEN, hash and the pieces giving check.
    Display,
    /// Debug: `perft N`, or `go perft N` as in Stockfish, counts the
    /// positions `N` plies deep, split by first move.
    Perft(u8),
    /// Debug: `bench [depth]` runs the fixed speed test (see `bench`).
    Bench(Option<u8>),
    /// Debug: `play [white|black]` starts a console game against the
    /// engine, with the human on the given side (White by default).
    Play(Side),
}

/// Parses one line of input. Returns `None` for empty or unknown lines and
/// for a `position` or `setoption` without its required parts: the UCI spec
/// says unknown input is ignored.
pub fn parse(line: &str) -> Option<Command> {
    let mut tokens = line.split_whitespace();
    match tokens.next()? {
        "uci" => Some(Command::Uci),
        "isready" => Some(Command::IsReady),
        "ucinewgame" => Some(Command::UciNewGame),
        "position" => parse_position(&tokens.collect::<Vec<_>>()),
        "setoption" => parse_setoption(&tokens.collect::<Vec<_>>()),
        "go" => parse_go(&tokens.collect::<Vec<_>>()),
        "stop" => Some(Command::Stop),
        "quit" => Some(Command::Quit),
        "d" => Some(Command::Display),
        "perft" => parse_depth(tokens.next()),
        "bench" => match tokens.next() {
            None => Some(Command::Bench(None)),
            Some(depth) => depth.parse().ok().map(|d| Command::Bench(Some(d))),
        },
        "play" => match tokens.next() {
            None | Some("white") => Some(Command::Play(Side::White)),
            Some("black") => Some(Command::Play(Side::Black)),
            Some(_) => None,
        },
        _ => None,
    }
}

fn parse_go(tokens: &[&str]) -> Option<Command> {
    if tokens.first() == Some(&"perft") {
        return parse_depth(tokens.get(1).copied());
    }
    Some(Command::Go(GoArgs {
        depth: go_value(tokens, "depth"),
        nodes: go_value(tokens, "nodes"),
        movetime: go_value(tokens, "movetime"),
        infinite: tokens.contains(&"infinite"),
        wtime: clock_value(tokens, "wtime"),
        btime: clock_value(tokens, "btime"),
        winc: clock_value(tokens, "winc"),
        binc: clock_value(tokens, "binc"),
        movestogo: go_value(tokens, "movestogo"),
    }))
}

/// A clock argument of `go`, in milliseconds. Some GUIs send a negative
/// time when the flag is about to fall; it counts as 0, so the engine
/// moves at once instead of ignoring the clock.
fn clock_value(tokens: &[&str], name: &str) -> Option<u64> {
    go_value::<i64>(tokens, name).map(|ms| ms.max(0) as u64)
}

/// The value after the `go` argument `name`, which may come anywhere among
/// the arguments; `None` when it is missing or its value is bad.
fn go_value<T: FromStr>(tokens: &[&str], name: &str) -> Option<T> {
    tokens
        .windows(2)
        .find(|pair| pair[0] == name)
        .and_then(|pair| pair[1].parse().ok())
}

fn parse_depth(token: Option<&str>) -> Option<Command> {
    token?.parse().ok().map(Command::Perft)
}

fn parse_position(tokens: &[&str]) -> Option<Command> {
    let moves_at = tokens.iter().position(|&t| t == "moves");
    let (head, moves) = match moves_at {
        Some(i) => (&tokens[..i], &tokens[i + 1..]),
        None => (tokens, &[][..]),
    };
    let start = match head {
        ["startpos"] => StartingPosition::StartPos,
        ["fen", fen @ ..] if !fen.is_empty() => StartingPosition::Fen(fen.join(" ")),
        _ => return None,
    };
    Some(Command::Position {
        start,
        moves: moves.iter().map(|m| m.to_string()).collect(),
    })
}

fn parse_setoption(tokens: &[&str]) -> Option<Command> {
    if tokens.first() != Some(&"name") {
        return None;
    }
    let value_at = tokens.iter().position(|&t| t == "value");
    let name_end = value_at.unwrap_or(tokens.len());
    let name = tokens[1..name_end].join(" ");
    if name.is_empty() {
        return None;
    }
    let value = value_at.map(|i| tokens[i + 1..].join(" "));
    Some(Command::SetOption { name, value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_commands() {
        assert_eq!(parse("uci"), Some(Command::Uci));
        assert_eq!(parse("  isready  "), Some(Command::IsReady));
        assert_eq!(parse("ucinewgame"), Some(Command::UciNewGame));
        assert_eq!(parse("stop"), Some(Command::Stop));
        assert_eq!(parse("quit"), Some(Command::Quit));
    }

    /// A `go` command with these limits.
    fn go(depth: Option<u8>, nodes: Option<u64>, movetime: Option<u64>) -> Option<Command> {
        Some(Command::Go(GoArgs {
            depth,
            nodes,
            movetime,
            ..GoArgs::default()
        }))
    }

    #[test]
    fn go_infinite() {
        let infinite = |depth| {
            Some(Command::Go(GoArgs {
                depth,
                infinite: true,
                ..GoArgs::default()
            }))
        };
        assert_eq!(parse("go infinite"), infinite(None));
        assert_eq!(parse("go depth 3 infinite"), infinite(Some(3)));
    }

    #[test]
    fn go_clock_arguments() {
        assert_eq!(
            parse("go movestogo 12 binc 200 wtime 60000 winc 100 btime 55000"),
            Some(Command::Go(GoArgs {
                wtime: Some(60_000),
                btime: Some(55_000),
                winc: Some(100),
                binc: Some(200),
                movestogo: Some(12),
                ..GoArgs::default()
            }))
        );
        // A negative time counts as 0; a bad value is ignored.
        assert_eq!(
            parse("go wtime -50 btime x infinite"),
            Some(Command::Go(GoArgs {
                wtime: Some(0),
                infinite: true,
                ..GoArgs::default()
            }))
        );
    }

    #[test]
    fn go_limits_come_in_any_order() {
        assert_eq!(parse("go"), go(None, None, None));
        assert_eq!(parse("go nodes 9 depth 5"), go(Some(5), Some(9), None));
        assert_eq!(parse("go nodes 5000"), go(None, Some(5000), None));
        assert_eq!(parse("go movetime 250"), go(None, None, Some(250)));
        assert_eq!(
            parse("go movetime 250 nodes 70000 depth 8"),
            go(Some(8), Some(70_000), Some(250))
        );
    }

    #[test]
    fn bad_go_values_are_ignored() {
        assert_eq!(parse("go depth x"), go(None, None, None));
        assert_eq!(parse("go depth 300"), go(None, None, None));
        assert_eq!(parse("go nodes -5 depth 3"), go(Some(3), None, None));
        assert_eq!(parse("go movetime 1.5"), go(None, None, None));
        assert_eq!(parse("go nodes"), go(None, None, None));
        assert_eq!(parse("go movetime 0 nodes 1"), go(None, Some(1), Some(0)));
    }

    #[test]
    fn debug_commands() {
        assert_eq!(parse("d"), Some(Command::Display));
        assert_eq!(parse("perft 4"), Some(Command::Perft(4)));
        assert_eq!(parse("go perft 4"), Some(Command::Perft(4)));
        assert_eq!(parse("bench"), Some(Command::Bench(None)));
        assert_eq!(parse("bench 3"), Some(Command::Bench(Some(3))));
        assert_eq!(parse("bench x"), None);
        assert_eq!(parse("perft"), None);
        assert_eq!(parse("perft x"), None);
        assert_eq!(parse("play"), Some(Command::Play(Side::White)));
        assert_eq!(parse("play black"), Some(Command::Play(Side::Black)));
        assert_eq!(parse("play red"), None);
    }

    #[test]
    fn empty_and_unknown_lines_are_ignored() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("   "), None);
        assert_eq!(parse("hello"), None);
        assert_eq!(parse("position"), None);
        assert_eq!(parse("position fen"), None);
        assert_eq!(parse("setoption value 3"), None);
    }

    #[test]
    fn position_startpos_with_and_without_moves() {
        assert_eq!(
            parse("position startpos"),
            Some(Command::Position {
                start: StartingPosition::StartPos,
                moves: vec![],
            })
        );
        assert_eq!(
            parse("position startpos moves e2e4 e7e5"),
            Some(Command::Position {
                start: StartingPosition::StartPos,
                moves: vec!["e2e4".to_string(), "e7e5".to_string()],
            })
        );
    }

    #[test]
    fn position_fen_keeps_all_fen_fields() {
        let fen = "8/8/8/8/8/8/8/K6k w - - 0 1";
        assert_eq!(
            parse(&format!("position fen {fen} moves a1a2")),
            Some(Command::Position {
                start: StartingPosition::Fen(fen.to_string()),
                moves: vec!["a1a2".to_string()],
            })
        );
    }

    #[test]
    fn setoption_names_and_values_may_have_spaces() {
        assert_eq!(
            parse("setoption name Move Overhead value 30"),
            Some(Command::SetOption {
                name: "Move Overhead".to_string(),
                value: Some("30".to_string()),
            })
        );
        assert_eq!(
            parse("setoption name Clear Hash"),
            Some(Command::SetOption {
                name: "Clear Hash".to_string(),
                value: None,
            })
        );
    }
}
