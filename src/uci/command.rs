//! Turning one line of UCI input into a [`Command`]. Parsing is a pure
//! function, kept apart from executing, so it can be tested on strings.

use crate::types::Side;

/// The start of a `position` command: which position the moves start from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartingPosition {
    /// `startpos`: the standard starting position.
    StartPos,
    /// The FEN text as sent, checked later by `Position::from_fen`.
    Fen(String),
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
    /// `go [depth N]`. The clock arguments (`wtime`, `movetime` and the
    /// rest) are ignored: the search runs to a fixed depth. Time management
    /// is planned next (roadmap).
    Go {
        /// How many moves deep to search; `None` means the default depth.
        depth: Option<u8>,
    },
    /// `stop`: end the search now. The search is not interruptible yet, so
    /// this does nothing.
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
    // `depth` may come anywhere among the arguments; a bad value is ignored.
    let depth = tokens
        .windows(2)
        .find(|pair| pair[0] == "depth")
        .and_then(|pair| pair[1].parse().ok());
    Some(Command::Go { depth })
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
        assert_eq!(
            parse("go wtime 1000 btime 1000"),
            Some(Command::Go { depth: None })
        );
        assert_eq!(parse("go"), Some(Command::Go { depth: None }));
        assert_eq!(
            parse("go wtime 1000 depth 5"),
            Some(Command::Go { depth: Some(5) })
        );
        assert_eq!(parse("go depth x"), Some(Command::Go { depth: None }));
        assert_eq!(parse("stop"), Some(Command::Stop));
        assert_eq!(parse("quit"), Some(Command::Quit));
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
