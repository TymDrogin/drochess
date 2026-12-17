//! The command line: `drochess perft N`, `drochess bench [depth]` and
//! unknown words, run on the real binary.

use std::io::{Read, Write};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Runs `drochess` with `args` and an empty standard input, so a build that
/// falls back to the UCI loop sees the end of input and exits instead of
/// waiting.
fn drochess(args: &[&str]) -> Output {
    drochess_with_input(args, b"")
}

/// Runs `drochess` with `args`, writes `input` to its standard input and
/// closes it. A run that takes longer than `TIME_LIMIT` is killed and fails
/// the test, rather than hanging it.
fn drochess_with_input(args: &[&str], input: &[u8]) -> Output {
    const TIME_LIMIT: Duration = Duration::from_secs(60);
    let mut child = Command::new(env!("CARGO_BIN_EXE_drochess"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the drochess binary should start");
    // Dropping the pipe closes it: the end of input.
    child.stdin.take().unwrap().write_all(input).unwrap();
    // Read both pipes on their own threads, so a full pipe can't block the
    // engine while this thread waits for it to exit.
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).map(|_| bytes)
    });
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stderr.read_to_end(&mut bytes).map(|_| bytes)
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if start.elapsed() > TIME_LIMIT {
            child.kill().unwrap();
            panic!("drochess {args:?} still running after {TIME_LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    Output {
        status,
        stdout: out.join().unwrap().unwrap(),
        stderr: err.join().unwrap().unwrap(),
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn perft_counts_from_the_start_position_and_exits() {
    let output = drochess(&["perft", "3"]);
    let stdout = text(&output.stdout);
    assert!(output.status.success(), "exit status {}", output.status);
    // One line per first move, as the console's `perft 3` prints them.
    assert!(stdout.contains("e2e4: 600\n"), "{stdout}");
    assert_eq!(stdout.lines().filter(|l| l.contains(": ")).count(), 20 + 2);
    assert!(stdout.contains("Nodes searched: 8902\n"), "{stdout}");
    assert!(stdout.contains("Time: "), "{stdout}");
}

#[test]
fn perft_without_a_depth_is_an_error() {
    let output = drochess(&["perft"]);
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("perft <depth>"));
}

#[test]
fn perft_with_a_bad_depth_is_an_error() {
    for depth in ["x", "-1", "300"] {
        let output = drochess(&["perft", depth]);
        assert!(!output.status.success(), "perft {depth} should fail");
        assert!(text(&output.stderr).contains(depth), "perft {depth}");
        assert!(output.stdout.is_empty(), "perft {depth}");
    }
}

#[test]
fn an_unknown_word_prints_the_usage_and_fails() {
    let output = drochess(&["frobnicate"]);
    let stderr = text(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("frobnicate"), "{stderr}");
    for usage in ["drochess bench [depth]", "drochess perft <depth>"] {
        assert!(stderr.contains(usage), "{stderr}");
    }
}

#[test]
fn bench_still_runs_and_exits() {
    let output = drochess(&["bench", "1"]);
    assert!(output.status.success());
    assert!(text(&output.stdout).contains("Nodes searched  : "));
}

#[test]
fn no_arguments_starts_the_uci_loop() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_drochess"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"isready\nquit\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(text(&output.stdout), "readyok\n");
}

#[test]
fn the_end_of_input_stops_a_search_and_exits() {
    // `go infinite` never ends on its own; the end of input stops it, it
    // answers, and the engine exits.
    let output = drochess_with_input(&[], b"position startpos\ngo infinite\n");
    let stdout = text(&output.stdout);
    assert!(output.status.success(), "exit status {}", output.status);
    assert_eq!(stdout.matches("bestmove ").count(), 1, "{stdout}");
}
