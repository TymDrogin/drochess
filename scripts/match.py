#!/usr/bin/env python3
"""Plays two builds of drochess against each other with fastchess and prints
the Elo difference of the new build over the old one (roadmap M5.2, D23).

    python3 scripts/match.py                      # this checkout vs the latest tag
    python3 scripts/match.py --old v0.1.0 --games 400 --tc 10+0.1
    python3 scripts/match.py --old dev --new HEAD

Each build is any git reference (a tag, branch or commit); `--new` defaults
to the files as they are now, uncommitted changes included. Old builds are
compiled in a temporary git worktree, so the checkout is not touched.
Binaries are kept in target/match/ and reused when their commit has not
changed.

Needs fastchess (https://github.com/Disservin/fastchess) on the PATH, or
given with --fastchess. Run from the repository root.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile

BOOK = "books/noob_3moves_500.epd"
MATCH_DIR = "target/match"


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True,
                          text=True).stdout.strip()


def latest_tag():
    """The highest version tag. Not `git describe`: release tags sit on
    `main`, so from `dev` it would find an older one."""
    return git("tag", "--list", "v*", "--sort=-v:refname").splitlines()[0]


def cargo_build(cwd=".", env=None):
    """A quiet release build that shows the compiler's output only on failure."""
    result = subprocess.run(["cargo", "build", "--release"], cwd=cwd, env=env,
                            capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(result.stderr)


def build_working_tree():
    """Builds the checkout as it is and copies the binary aside, so that
    rebuilding the old one can't replace it mid-match."""
    print("Building the working tree...", flush=True)
    cargo_build()
    path = os.path.join(MATCH_DIR, "drochess-working-tree")
    shutil.copy("target/release/drochess", path)
    return path


def build_ref(ref):
    """Builds a git reference in a temporary worktree; returns the binary."""
    commit = git("rev-parse", "--short", ref + "^{commit}")
    path = os.path.join(MATCH_DIR, f"drochess-{commit}")
    if os.path.exists(path):
        print(f"Reusing the build of {ref} ({commit})", flush=True)
        return path
    print(f"Building {ref} ({commit})...", flush=True)
    with tempfile.TemporaryDirectory() as tree:
        git("worktree", "add", "--detach", tree, commit)
        try:
            cargo_build(cwd=tree, env={**os.environ,
                                       "CARGO_TARGET_DIR": os.path.abspath("target/match-build")})
            shutil.copy("target/match-build/release/drochess", path)
        finally:
            git("worktree", "remove", "--force", tree)
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--old", help="git reference of the old build (default: the latest tag)")
    parser.add_argument("--new", help="git reference of the new build (default: the working tree)")
    parser.add_argument("--games", type=int, default=200, help="number of games, rounded up to even (default 200)")
    parser.add_argument("--tc", default="10+0.1", help="time control, seconds+increment (default 10+0.1)")
    parser.add_argument("--concurrency", type=int, default=os.cpu_count(), help="games at once (default: one per core)")
    parser.add_argument("--fastchess", default="fastchess", help="path to the fastchess binary")
    args = parser.parse_args()

    if shutil.which(args.fastchess) is None:
        sys.exit(f"fastchess not found: {args.fastchess} (see --help)")
    os.makedirs(MATCH_DIR, exist_ok=True)

    old_ref = args.old or latest_tag()
    new_ref = args.new or "working tree"
    new = build_ref(args.new) if args.new else build_working_tree()
    old = build_ref(old_ref)

    # Every opening is played twice, once with each colour (-repeat), so
    # neither build gets the better side of an opening more often.
    # fastchess runs inside target/match, where it may leave a config.json
    # for resuming, so every path it gets is absolute.
    command = [
        args.fastchess,
        "-engine", f"cmd={os.path.abspath(new)}", f"name=new ({new_ref})",
        "-engine", f"cmd={os.path.abspath(old)}", f"name=old ({old_ref})",
        "-each", f"tc={args.tc}",
        "-openings", f"file={os.path.abspath(BOOK)}", "format=epd", "order=random",
        "-rounds", str((args.games + 1) // 2), "-games", "2", "-repeat",
        "-concurrency", str(args.concurrency),
        "-pgnout", "file=last-match.pgn",
    ]
    print(f"Playing {2 * ((args.games + 1) // 2)} games at {args.tc}...", flush=True)
    result = subprocess.run(command, cwd=MATCH_DIR, capture_output=True, text=True)
    output = result.stdout
    with open(os.path.join(MATCH_DIR, "last-match.log"), "w") as log:
        log.write(output + result.stderr)
    if result.returncode != 0:
        sys.exit(f"fastchess failed; see {MATCH_DIR}/last-match.log")

    # fastchess prints running totals; the last block is the final result.
    final = output[output.rfind("Results of"):]
    elo = re.search(r"Elo: (\S+) \+/- ([\d.]+)", final)
    games = re.search(r"Games: .*", final)
    print()
    print(final.strip())
    if elo:
        print(f"\nNew vs old: {elo.group(1)} ± {elo.group(2)} Elo ({games.group(0) if games else ''})")
    problems = [line for line in output.splitlines()
                if re.search(r"illegal|disconnect|timeout|loses on time|crash", line, re.I)]
    if problems:
        print(f"\n{len(problems)} problem lines in the log, for example:\n" + "\n".join(problems[:5]))


if __name__ == "__main__":
    main()
