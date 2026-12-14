# Regenerates docs/demos/M4.md from the release build.
# Run from the repository root: cargo build --release && python3 scripts/demo_m4.py > docs/demos/M4.md
import subprocess, io, contextlib
def session(lines):
    p=subprocess.Popen(['./target/release/drochess'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
    for l in lines:
        print('> '+l)
        p.stdin.write(l+'\nisready\n'); p.stdin.flush()
        while True:
            o=p.stdout.readline()
            if o.strip()=='readyok': break
            print(o,end='')
    p.stdin.write('quit\n'); p.stdin.close(); p.wait()
print("# M4 demo: UCI and debug commands\n\nLines starting with `>` are what was typed. Output is real, from the release build (regenerate with `scripts/demo_m4.py`).\n")
print("## M4.1: UCI handshake, position, go, setoption\n```")
session(["uci","position startpos moves e2e4 e7e5 g1f3","go","setoption name Hash value 16","position startpos moves e2e5","position fen r3k2r/8/8/8/8/8/8/R3K2R w KQkq -","go"])
print('```\n\n## M4.2: `d` in a double check\n```')
session(["position fen 4k3/8/3N4/8/8/8/8/4R1K1 b - - 0 1","d"])
print('```\n\n## M4.2: `perft` (startpos depth 2, then `go perft 6`; the per-move list is shortened)\n```')
session(["position startpos","perft 2"])
print('```\n```')
buf=io.StringIO()
with contextlib.redirect_stdout(buf): session(["go perft 6"])
lines=buf.getvalue().splitlines()
print('\n'.join(lines[:4]+['...']+lines[-4:]))
print("```\n\n## M4.2: `play` (you are Black; Fool's mate)\n```")
session(["position startpos moves f2f3 e7e5 g2g4","play black","e2e5","d8h4"])
print('```')
print("\n## M4.3: random `go`, and the `Seed` option to replay\n```")
session(["uci","position startpos","go","go","go","setoption name Seed value 42","go","go","ucinewgame","go","go","setoption name Seed value x"])
print("```\n\nWith Seed 42 the moves after `ucinewgame` repeat exactly.\n\n## M4.3: `play` against the random mover (first moves)\n```")
buf=io.StringIO()
with contextlib.redirect_stdout(buf): session(["setoption name Seed value 7","play","e2e4","d2d4"])
print('\n'.join(l for l in buf.getvalue().splitlines() if l.startswith(('>','Engine','Your','Illegal'))))
print('```')
