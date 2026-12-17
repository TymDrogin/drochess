# Drochess

A chess engine in Rust, being finished step by step from the author's
hand-written `v0.1.0`.

- Before planning or changing code, read [docs/ROADMAP.md](docs/ROADMAP.md) (what
  comes next) and [docs/DECISIONS.md](docs/DECISIONS.md) (D1–D36, the agreed
  design). When work would contradict a decision, raise it with the author; a
  changed decision is recorded in DECISIONS.md with its date and reason.
- When you finish a milestone or search feature, add a row to
  [docs/PROGRESS.md](docs/PROGRESS.md), measured as that file describes.

## Working with the author

The author is the coordinator's approver; every step passes through them:

1. Propose the task's scope (one roadmap item) and wait for approval.
2. Work on the branch your session is assigned. Cloud sessions are given a
   `claude/…` branch and their own copy of the repository. Without an
   assigned branch, create `task/<name>` from `dev` in the worktree
   `.claude/worktrees/<name>` ([docs/WORKFLOW.md](docs/WORKFLOW.md)).
3. Push the branch, open a pull request into `dev`, and wait for CI to be
   green: build and test, clippy, formatting.
4. The author reviews and merges on GitHub with a merge commit. Then update the
   local `dev`, remove the worktree, and check the task off.

`dev` and `main` change only through merged pull requests.

## Commits and pull requests

- Commit messages and pull request descriptions carry no Claude attribution
  lines (no `Co-Authored-By`, no "Generated with").
- Run `cargo fmt` before every commit.
- A bug fix ships with its test, the test committed first, so the history
  shows it failing, then passing.
- Explain each pull request in plain language for the author, who is learning
  the workflow: what changed, why, and anything they need to do on GitHub.
