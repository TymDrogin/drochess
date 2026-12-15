//! Debug commands for people at a console, outside the UCI standard (D17):
//! `d`, `perft N` and `play`. Their output follows Stockfish where it has
//! the same command, so the two engines' answers can be compared.

use std::io::{self, Write};
use std::time::Instant;

use super::Uci;
use crate::movegen::{attackers_to, is_in_check, legal_moves, perft_divide};
use crate::types::{Move, PieceType, Side, Square};

impl Uci {
    /// `d`: the board, then its FEN, Zobrist key and the pieces giving check.
    pub(super) fn display(&self, out: &mut impl Write) -> io::Result<()> {
        let pos = &self.position;
        writeln!(out, "{pos}")?;
        writeln!(out, "Fen: {}", pos.to_fen())?;
        writeln!(out, "Key: {:016X}", pos.zobrist_key)?;
        let checkers: Vec<String> = match self.king_square() {
            Some(king) => attackers_to(pos, king, pos.side_to_move.opposite())
                .map(|sq| sq.to_algebraic_notation())
                .collect(),
            None => Vec::new(),
        };
        writeln!(out, "Checkers: {}", checkers.join(" "))
    }

    /// `perft N`: the leaf count under each legal move, then the total, as
    /// Stockfish's `go perft N` prints them, plus the time taken.
    pub(super) fn perft(&self, depth: u8, out: &mut impl Write) -> io::Result<()> {
        let start = Instant::now();
        let divide = perft_divide(&self.position, depth);
        let elapsed = start.elapsed();
        for (m, nodes) in &divide {
            writeln!(out, "{}: {nodes}", m.to_uci())?;
        }
        let total: u64 = if depth == 0 {
            1
        } else {
            divide.iter().map(|(_, nodes)| nodes).sum()
        };
        let nps = (total as f64 / elapsed.as_secs_f64().max(1e-9)) as u64;
        writeln!(out)?;
        writeln!(out, "Nodes searched: {total}")?;
        writeln!(
            out,
            "Time: {} ms ({nps} nodes per second)",
            elapsed.as_millis()
        )
    }

    /// `play`: starts a console game from the current position.
    pub(super) fn start_game(&mut self, human: Side, out: &mut impl Write) -> io::Result<()> {
        self.game = Some(human);
        writeln!(out, "{}", self.position)?;
        self.continue_game(out)
    }

    /// The human's move in a `play` game, as UCI text such as `e2e4`.
    pub(super) fn play_move(&mut self, text: &str, out: &mut impl Write) -> io::Result<()> {
        let legal = legal_moves(&self.position);
        match legal.into_iter().find(|m| m.to_uci() == text) {
            Some(m) => {
                self.play(m);
                self.continue_game(out)
            }
            None => writeln!(out, "Illegal move: {text}. Your move:"),
        }
    }

    /// Lets the engine move until it is the human's turn or the game ends.
    fn continue_game(&mut self, out: &mut impl Write) -> io::Result<()> {
        let Some(human) = self.game else {
            return Ok(());
        };
        loop {
            if let Some(result) = self.game_result() {
                writeln!(out, "{result}")?;
                self.game = None;
                return Ok(());
            }
            if self.position.side_to_move == human {
                return writeln!(out, "Your move:");
            }
            if let Some(m) = self.choose_move() {
                writeln!(out, "Engine plays {}", m.to_uci())?;
                self.play(m);
                writeln!(out, "{}", self.position)?;
            }
        }
    }

    /// Plays `m` in the game, remembering the position it leaves.
    fn play(&mut self, m: Move) {
        self.history.push(self.position.zobrist_key);
        self.position = self.position.make_move(m);
    }

    /// How the game ends in the current position, or `None` if it goes on.
    /// Mate comes first: a mate on the 50-move rule's last move counts.
    fn game_result(&self) -> Option<String> {
        let pos = &self.position;
        if legal_moves(pos).is_empty() {
            if !is_in_check(pos) {
                return Some("Stalemate. Draw.".to_string());
            }
            let winner = match pos.side_to_move.opposite() {
                Side::White => "White",
                Side::Black => "Black",
            };
            return Some(format!("Checkmate. {winner} wins."));
        }
        if pos.repetitions(&self.history) >= 2 {
            return Some("Threefold repetition. Draw.".to_string());
        }
        if pos.fifty_move_rule_reached() {
            return Some("50-move rule. Draw.".to_string());
        }
        None
    }

    /// The square of the side to move's king, if it has one.
    fn king_square(&self) -> Option<Square> {
        let pos = &self.position;
        pos.board
            .get_bitboard_of(PieceType::King, pos.side_to_move)
            .lsb()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::run_lines;

    #[test]
    fn d_shows_fen_key_and_checkers() {
        let (_, out) = run_lines(&["position fen 4k3/8/3N4/8/8/8/8/4R1K1 b - - 0 1", "d"]);
        assert!(out.contains("Fen: 4k3/8/3N4/8/8/8/8/4R1K1 b - - 0 1\n"));
        assert!(out.contains("Key: "));
        assert!(out.ends_with("Checkers: e1 d6\n"));
    }

    #[test]
    fn perft_divide_and_total() {
        let (_, out) = run_lines(&["position startpos", "perft 3"]);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 20 + 3);
        assert!(lines.contains(&"e2e4: 600"));
        assert_eq!(lines[20], "");
        assert_eq!(lines[21], "Nodes searched: 8902");
        assert!(lines[22].starts_with("Time: "));
    }

    #[test]
    fn go_perft_is_the_same_command() {
        let (_, out) = run_lines(&["go perft 1"]);
        assert!(out.contains("Nodes searched: 20\n"));
    }

    #[test]
    fn play_answers_moves_and_rejects_illegal_ones() {
        let (uci, out) = run_lines(&["play", "e2e5", "e2e4"]);
        assert!(out.contains("Illegal move: e2e5. Your move:\n"));
        assert!(out.contains("Engine plays "));
        // White moved, the engine answered: White to move again.
        assert_eq!(uci.position.full_move_count, 2);
        assert!(uci.game.is_some());
    }

    #[test]
    fn play_as_black_lets_the_engine_start() {
        let (uci, out) = run_lines(&["play black"]);
        assert!(out.contains("Engine plays "));
        assert!(out.ends_with("Your move:\n"));
        assert_eq!(uci.position.to_fen().split(' ').nth(1), Some("b"));
    }

    #[test]
    fn play_ends_on_checkmate() {
        // Black to play Qh4#.
        let (uci, out) = run_lines(&[
            "position startpos moves f2f3 e7e5 g2g4",
            "play black",
            "d8h4",
        ]);
        assert!(out.ends_with("Checkmate. Black wins.\n"));
        assert!(uci.game.is_none());
    }

    #[test]
    fn moves_are_ignored_outside_a_game() {
        let (uci, out) = run_lines(&["e2e4"]);
        assert_eq!(out, "");
        assert_eq!(uci.position.full_move_count, 1);
    }

    #[test]
    fn play_ends_on_threefold_repetition() {
        // Both knights out and back twice: the start position a third time.
        let (uci, out) = run_lines(&[
            "position startpos moves g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1",
            "play black",
            "f6g8",
        ]);
        assert!(out.ends_with("Threefold repetition. Draw.\n"), "{out}");
        assert!(uci.game.is_none());
    }

    #[test]
    fn play_ends_on_the_fifty_move_rule() {
        let (_, out) = run_lines(&[
            "position fen 4k3/8/8/8/8/8/8/R3K3 w - - 99 80",
            "play black",
        ]);
        assert!(out.ends_with("50-move rule. Draw.\n"), "{out}");
    }
}
