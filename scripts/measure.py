#!/usr/bin/env python3
"""Measures every column of both tables in docs/PROGRESS.md and prints the
two new rows (roadmap M5.3, D23). Each measurement follows "How each column
is measured" in that file.

    python3 scripts/measure.py "M5: measuring"
    python3 scripts/measure.py "M5: measuring" --elo          # also plays a 200-game match
    python3 scripts/measure.py "M5: measuring" --write        # inserts the rows into PROGRESS.md

`--old` names the previous row's build (default: the latest version tag).
Its bench runs next to this build's, on the same machine, so the speeds can
be compared; an old build without `bench` is skipped. `perft 6` is run the
same way only when move-generation code changed since that build (see
MOVEGEN_PATHS), or with `--perft`; otherwise its column reads "not run".
Each speed is the average of 10 runs, the two builds taking turns. The PR
count is the pull requests merged since that tag.

Needs tokei (`cargo install tokei`) and a C compiler (`cc`), for the peak
memory launcher. `--elo` also needs fastchess (see scripts/match.py).
Run from the repository root, on a clean checkout, since the build-time
measurement starts with `cargo clean`.
"""
import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import statistics
import time

from match import build_ref, latest_tag  # scripts/match.py

BINARY = "target/release/drochess"
# Code that `perft` exercises: if none of it changed since the old build,
# perft speed can't have changed either, and measuring it is skipped.
MOVEGEN_PATHS = ["src/movegen", "src/position", "src/types", "Cargo.toml", ".cargo"]
# Speeds are the average of this many runs (cloud machines are noisy).
SPEED_RUNS = 10
PROGRESS = "docs/PROGRESS.md"

# Reading a child's peak memory from Python itself would include Python's
# own pages (it forks first), so a tiny C program starts the engine and
# reports the engine's maximum resident set size from wait4.
PEAK_RSS_C = r"""
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
int main(int argc, char **argv) {
    pid_t pid = vfork();
    if (pid == 0) { execv(argv[1], argv + 1); _exit(127); }
    int status; struct rusage usage;
    wait4(pid, &status, 0, &usage);
    fprintf(stderr, "peak_rss_kb %ld\n", usage.ru_maxrss);
    return WEXITSTATUS(status);
}
"""


def run(*command, **kwargs):
    return subprocess.run(command, capture_output=True, text=True, **kwargs)


# --- Engine table -----------------------------------------------------------

def bench(binary):
    """Total nodes and nodes per second, or None if the build has no bench."""
    # No input, so a build without `bench` (which ignores its arguments and
    # waits for UCI commands) sees the end of input and exits at once.
    out = run(binary, "bench", stdin=subprocess.DEVNULL, timeout=600).stdout
    nodes = re.search(r"Nodes searched\s*:\s*(\d+)", out)
    nps = re.search(r"Nodes/second\s*:\s*(\d+)", out)
    if not (nodes and nps):
        return None
    return int(nodes.group(1)), int(nps.group(1))




def perft_speed(binary):
    """Nodes per second of start-position `perft 6`, or None if the build
    has no `perft` command (before M4)."""
    out = run(binary, input="perft 6\nquit\n", timeout=600).stdout
    nps = re.search(r"\((\d+) nodes per second\)", out)
    return int(nps.group(1)) if nps else None


def average_speeds(new_binary, old_binary, measure):
    """Runs `measure` SPEED_RUNS times on each build, taking turns so that a
    slow spell of the machine hits both alike. Returns the list of results for
    each build, or None for a build without the command."""
    new, old = [], []
    for _ in range(SPEED_RUNS):
        new.append(measure(new_binary))
        old.append(measure(old_binary))
    return (None if None in new else new), (None if None in old else old)


def mean(values):
    return statistics.mean(values)


def spread(values):
    """How far the runs are from their average, in percent (the standard
    deviation), so a reader can tell a real change from noise."""
    return statistics.stdev(values) / statistics.mean(values) * 100


def binary_size():
    """Size in KB as built and after strip."""
    with tempfile.TemporaryDirectory() as tmp:
        stripped = os.path.join(tmp, "drochess")
        shutil.copy(BINARY, stripped)
        subprocess.run(["strip", stripped], check=True)
        return os.path.getsize(BINARY) // 1000, os.path.getsize(stripped) // 1000


def peak_memory_mb():
    """Peak resident memory of `drochess bench`, in MB."""
    launcher = "target/peak_rss"
    with tempfile.NamedTemporaryFile("w", suffix=".c") as source:
        source.write(PEAK_RSS_C)
        source.flush()
        subprocess.run(["cc", "-O2", "-o", launcher, source.name], check=True)
    err = run(launcher, BINARY, "bench").stderr
    return int(re.search(r"peak_rss_kb (\d+)", err).group(1)) / 1024


# --- Code table -------------------------------------------------------------

def split_engine_and_tests(tmp):
    """Copies the sources into tmp/engine and tmp/tests: each file in src/
    is cut at its first `#[cfg(test)]` line, the rest going to the tests,
    and everything in tests/ is test code. Returns the two folders."""
    engine, tests = os.path.join(tmp, "engine"), os.path.join(tmp, "tests")
    for root, _, files in os.walk("src"):
        for name in files:
            if not name.endswith(".rs"):
                continue
            path = os.path.join(root, name)
            lines = open(path).read().splitlines(keepends=True)
            cut = next((i for i, line in enumerate(lines)
                        if line.strip() == "#[cfg(test)]"), len(lines))
            for folder, part in ((engine, lines[:cut]), (tests, lines[cut:])):
                target = os.path.join(folder, path)
                os.makedirs(os.path.dirname(target), exist_ok=True)
                open(target, "w").write("".join(part))
    if os.path.isdir("tests"):
        shutil.copytree("tests", os.path.join(tests, "tests"))
    return engine, tests


def tokei(folder):
    """Rust code and comment lines in a folder."""
    rust = json.loads(run("tokei", "--output", "json", folder).stdout)["Rust"]
    return rust["code"], rust["comments"]


def count_in_engine(engine, pattern):
    total = 0
    for root, _, files in os.walk(engine):
        for name in files:
            total += len(re.findall(pattern, open(os.path.join(root, name)).read()))
    return total


def tests_passing():
    out = run("cargo", "test").stdout
    passed = sum(int(n) for n in re.findall(r"(\d+) passed", out))
    ignored = sum(int(n) for n in re.findall(r"(\d+) ignored", out))
    return passed, ignored


def clippy_warnings():
    """Distinct warnings: the same one reported for several targets counts once."""
    out = run("cargo", "clippy", "--all-targets", "--message-format=json").stdout
    seen = set()
    for line in out.splitlines():
        message = json.loads(line)
        if message.get("reason") != "compiler-message":
            continue
        diagnostic = message["message"]
        if diagnostic["level"] != "warning" or not diagnostic["spans"]:
            continue
        span = diagnostic["spans"][0]
        seen.add((diagnostic["message"], span["file_name"], span["line_start"]))
    return len(seen)


def dependencies():
    out = run("cargo", "tree", "-e", "normal", "--prefix", "none").stdout
    crates = {line.split()[0] for line in out.splitlines() if line.strip()}
    return len(crates - {"drochess"})


def release_build_seconds(runs=1):
    """Wall-clock time of a clean release build (the median if runs > 1)."""
    times = []
    for _ in range(runs):
        subprocess.run(["cargo", "clean", "--quiet"], check=True)
        start = time.monotonic()
        subprocess.run(["cargo", "build", "--release", "--quiet"], check=True)
        times.append(time.monotonic() - start)
    return sorted(times)[runs // 2]


def movegen_changed(old_ref):
    """Whether any move-generation code differs between `old_ref` and the
    working tree (uncommitted changes included)."""
    paths = [f":(top){path}" for path in MOVEGEN_PATHS]  # from the repository root
    diff = subprocess.run(["git", "diff", "--quiet", old_ref, "--", *paths])
    if diff.returncode > 1:
        sys.exit(f"git diff against {old_ref} failed")
    return diff.returncode == 1


def merged_prs(old_ref):
    """Pull requests merged into this branch since the old build's tag."""
    log = subprocess.run(["git", "log", "--first-parent", "--merges", "--format=%s",
                          f"{old_ref}..HEAD"], capture_output=True, text=True).stdout
    return len(re.findall(r"^Merge pull request #\d+", log, re.M))


# --- Putting it together ----------------------------------------------------

def elo(old_ref):
    out = run(sys.executable, "scripts/match.py", "--old", old_ref).stdout
    found = re.search(r"New vs old: (\S+) ± (\S+) Elo", out)
    return f"{float(found.group(1)):+.0f} ± {float(found.group(2)):.0f}" if found else "?"


def thousands(n):
    return f"{n:,}"


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("label", help='the row label, such as "M5: measuring"')
    parser.add_argument("--old", help="the previous row's build (default: the latest tag)")
    parser.add_argument("--elo", action="store_true", help="play a match against --old for the Strength column")
    parser.add_argument("--perft", action="store_true",
                        help="measure perft speed even if move generation is unchanged")
    parser.add_argument("--write", action="store_true", help=f"insert the rows into {PROGRESS}")
    args = parser.parse_args()
    for tool in ("tokei", "cc", "strip"):
        if shutil.which(tool) is None:
            sys.exit(f"{tool} not found (see --help)")
    old_ref = args.old or latest_tag()

    print("Clean release build...", flush=True)
    build = release_build_seconds()
    os.makedirs("target/match", exist_ok=True)
    old_binary = build_ref(old_ref)
    print(f"Bench, {SPEED_RUNS} runs of each build...", flush=True)
    new_bench, old_bench = average_speeds(BINARY, old_binary, bench)
    if args.perft or movegen_changed(old_ref):
        print(f"Perft 6, {SPEED_RUNS} runs of each build...", flush=True)
        new_perft, old_perft = average_speeds(BINARY, old_binary, perft_speed)
    else:
        print(f"Perft 6 skipped: move generation unchanged since {old_ref}.", flush=True)
        new_perft, old_perft = None, None
    print("Size and memory...", flush=True)
    size, stripped = binary_size()
    memory = peak_memory_mb()
    print("Tests, clippy and line counts...", flush=True)
    passed, ignored = tests_passing()
    warnings = clippy_warnings()
    deps = dependencies()
    with tempfile.TemporaryDirectory() as tmp:
        engine, tests = split_engine_and_tests(tmp)
        engine_code, comments = tokei(engine)
        test_code, _ = tokei(tests)
        panics = count_in_engine(engine, r"\.unwrap\(\)|\.expect\(|panic!|unreachable!|todo!|unimplemented!")
        unsafes = count_in_engine(engine, r"\bunsafe\b")
    strength = elo(old_ref) if args.elo else "not measured"

    nodes = new_bench[0][0]
    nps = mean([n for _, n in new_bench])
    speed = f"{nps / 1e6:.1f} M ({thousands(nodes)} nodes)"
    date = datetime.date.today().isoformat()
    movegen = f"{mean(new_perft) / 1e6:.0f} M" if new_perft else "not run"
    engine_row = (f"| {args.label} | {date} | {speed} | {movegen} | {strength} | "
                  f"{size} KB ({stripped} KB stripped) | {memory:.1f} MB |")
    tests_text = thousands(passed) + (f" (+{ignored} ignored)" if ignored else "")
    code_row = (f"| {args.label} | {merged_prs(old_ref)} | {thousands(engine_code)} | "
                f"{thousands(test_code)} | {comments} | {tests_text} | {warnings} | "
                f"{panics} | {unsafes} | {deps} | {build:.1f} s |")

    print("\nEngine table:\n" + engine_row)
    print("\nCode table:\n" + code_row)
    new_bench_nps = [n for _, n in new_bench]
    print(f"\nAverages of {SPEED_RUNS} runs; ± is the run-to-run spread.")
    if old_bench:
        old_nps = mean([n for _, n in old_bench])
        change = (nps / old_nps - 1) * 100
        same = "same" if old_bench[0][0] == nodes else "different"
        print(f"Bench vs {old_ref} on this machine: "
              f"{thousands(round(old_nps))} (±{spread([n for _, n in old_bench]):.1f}%) → "
              f"{thousands(round(nps))} (±{spread(new_bench_nps):.1f}%) nodes/s "
              f"({change:+.1f}%), {same} node count")
    else:
        print(f"\n{old_ref} has no bench command, so there is no speed to compare.")
    if old_perft:
        change = (mean(new_perft) / mean(old_perft) - 1) * 100
        print(f"Perft 6 vs {old_ref} on this machine: "
              f"{thousands(round(mean(old_perft)))} (±{spread(old_perft):.1f}%) → "
              f"{thousands(round(mean(new_perft)))} (±{spread(new_perft):.1f}%) nodes/s "
              f"({change:+.1f}%)")
    if args.write:
        write_rows(engine_row, code_row)
        print(f"Rows added to {PROGRESS}.")


def write_rows(engine_row, code_row):
    """Adds each row after the last row of its table."""
    text = open(PROGRESS).read()
    for heading, row in (("### Engine", engine_row), ("### Code", code_row)):
        start = text.index(heading)
        end = text.index("\n\n", text.index("\n|", start) + 1)
        text = text[:end] + "\n" + row + text[end:]
    open(PROGRESS, "w").write(text)


if __name__ == "__main__":
    main()
