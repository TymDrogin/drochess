# Regenerates docs/demos/M5.md from the release build.
# Run from the repository root: cargo build --release && python3 scripts/demo_m5.py > docs/demos/M5.md
import subprocess


def run(args, stdin=None, keep=None):
    """Runs the engine and prints the command and its output, optionally
    keeping only the first and last `keep` lines."""
    shown = "drochess " + " ".join(args) if args else "drochess"
    print("$ " + shown + (f"   (typed: {stdin.splitlines()[0]})" if stdin else ""))
    out = subprocess.run(["./target/release/drochess", *args], input=stdin,
                         capture_output=True, text=True).stdout.splitlines()
    if keep and len(out) > 2 * keep:
        out = out[:keep] + ["..."] + out[-keep:]
    print("\n".join(out))


print("# M5 demo: measuring\n\nOutput is real, from the release build "
      "(regenerate with `scripts/demo_m5.py`). Long outputs are shortened with `...`.\n")
print("## M5.1: `bench` from the command line (default depth 4)\n```")
run(["bench"], keep=6)
print("```\n\n## M5.1: `bench 2` typed in the UCI loop\n```")
run([], stdin="bench 2\nquit\n", keep=4)
print("```\n\nThe node total is the same on every run and machine; only the time changes. "
      "Positions 1 and 2 match the published perft counts (start position and Kiwipete at depth 4).")
