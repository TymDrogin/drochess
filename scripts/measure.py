#!/usr/bin/env python3
"""Measures every column of both tables in docs/PROGRESS.md and prints the
two new rows (roadmap M5.3, D23). Each measurement follows "How each column
is measured" in that file.

    python3 scripts/measure.py "M5: measuring"
    python3 scripts/measure.py "M5: measuring" --elo          # also plays a 200-game match
    python3 scripts/measure.py "M5: measuring" --write        # inserts the rows into PROGRESS.md

`--old` names the previous row's build (default: the latest version tag).
Its bench and `perft 6` run next to this build's, on the same machine, so the speeds
can be compared; an old build without `bench` is skipped. The PR count is
the pull requests merged since that tag.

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
import time

from match import build_ref, latest_tag  # scripts/match.py

BINARY = "target/release/drochess"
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


def best_bench(binary, runs=3):
    """The fastest of a few runs: noise only ever slows a run down."""
    results = [bench(binary) for _ in range(runs)]
    if None in results:
        return None
    return results[0][0], max(nps for _, nps in results)


def perft_speed(binary):
    """Nodes per second of start-position `perft 6`, or None if the build
    has no `perft` command (before M4)."""
    out = run(binary, input="perft 6\nquit\n", timeout=600).stdout
    nps = re.search(r"\((\d+) nodes per second\)", out)
    return int(nps.group(1)) if nps else None


def best_perft_speed(binary, runs=3):
    """The fastest of a few `perft 6` runs, or None without `perft`."""
    results = [perft_speed(binary) for _ in range(runs)]
    return None if None in results else max(results)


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


def release_build_seconds(runs=3):
    """Median wall-clock time of a clean release build."""
    times = []
    for _ in range(runs):
        subprocess.run(["cargo", "clean", "--quiet"], check=True)
        start = time.monotonic()
        subprocess.run(["cargo", "build", "--release", "--quiet"], check=True)
        times.append(time.monotonic() - start)
    return sorted(times)[runs // 2]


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
    parser.add_argument("--write", action="store_true", help=f"insert the rows into {PROGRESS}")
    args = parser.parse_args()
    for tool in ("tokei", "cc", "strip"):
        if shutil.which(tool) is None:
            sys.exit(f"{tool} not found (see --help)")
    old_ref = args.old or latest_tag()

    print("Clean release builds (3 runs)...", flush=True)
    build = release_build_seconds()
    print("Bench, size and memory...", flush=True)
    os.makedirs("target/match", exist_ok=True)
    new_bench = best_bench(BINARY)
    old_binary = build_ref(old_ref)
    old_bench = best_bench(old_binary)
    print("Perft...", flush=True)
    new_perft = best_perft_speed(BINARY)
    old_perft = best_perft_speed(old_binary)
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

    nodes, nps = new_bench
    speed = f"{nps / 1e6:.1f} M ({thousands(nodes)} nodes)"
    date = datetime.date.today().isoformat()
    movegen = f"{new_perft / 1e6:.0f} M"
    engine_row = (f"| {args.label} | {date} | {speed} | {movegen} | {strength} | "
                  f"{size} KB ({stripped} KB stripped) | {memory:.1f} MB |")
    tests_text = thousands(passed) + (f" (+{ignored} ignored)" if ignored else "")
    code_row = (f"| {args.label} | {merged_prs(old_ref)} | {thousands(engine_code)} | "
                f"{thousands(test_code)} | {comments} | {tests_text} | {warnings} | "
                f"{panics} | {unsafes} | {deps} | {build:.1f} s |")

    print("\nEngine table:\n" + engine_row)
    print("\nCode table:\n" + code_row)
    if old_bench:
        change = (new_bench[1] / old_bench[1] - 1) * 100
        same = "same" if old_bench[0] == nodes else "different"
        print(f"\nBench vs {old_ref} on this machine: {thousands(old_bench[1])} → "
              f"{thousands(nps)} nodes/s ({change:+.1f}%), {same} node count")
    else:
        print(f"\n{old_ref} has no bench command, so there is no speed to compare.")
    if old_perft:
        change = (new_perft / old_perft - 1) * 100
        print(f"Perft 6 vs {old_ref} on this machine: {thousands(old_perft)} → "
              f"{thousands(new_perft)} nodes/s ({change:+.1f}%)")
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
