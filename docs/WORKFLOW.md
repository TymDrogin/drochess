# How we work: tasks, worktrees and pull requests

## The loop

Every piece of work in the [roadmap](ROADMAP.md) goes through the same steps:

1. **Agree on the scope.** Before a task starts, its scope is proposed and the
   author approves it.
2. **Work in a worktree.** The task gets its own branch, `task/<name>`, checked
   out in its own folder.
3. **Open a pull request into `dev`.** CI runs: build and test, clippy,
   formatting, and the slow tests in a release build (deep perft and the
   `bench` node counts, about a minute). The `protect dev and main` ruleset
   requires build and test, clippy and formatting; the slow tests are checked
   too but not required until the author adds them to the ruleset.
4. **Review and merge** on GitHub with **"Create a merge commit"** (not squash
   or rebase, which would lose the test-first history and change commit IDs).
   Then delete the branch.
5. **Clean up** the worktree and update the local `dev`.

Nothing is pushed to `dev` or `main` directly. `main` is updated from `dev` at
releases.

**Fewer pull requests** (2026-12-17): plan and docs changes ride in the
next task's pull request (for example a roadmap tick, or the plan for the
next step). A pull request with only docs is opened when no task is
running to carry it.

## What a worktree is

A git repository normally has one working folder, so it can only have one
branch checked out at a time. Switching branches swaps the files under your
feet, and half-finished work has to be committed or stashed first.

A **worktree** is an extra working folder attached to the same repository, with
a different branch checked out:

```
drochess/                                  → dev
drochess/.claude/worktrees/fix-castling/   → task/fix-castling
drochess/.claude/worktrees/sliders/        → task/sliders
```

All folders share one history (no second clone). Each folder has its own branch
and its own uncommitted files. That gives you:

- **Isolation:** work on a task never disturbs `dev` or another task. Two
  tasks, or two Claude sessions, can run side by side.
- **Cheap experiments:** a failed attempt is thrown away by removing its folder.
- **Old versions on the side:** for example, check out `v0.1.0` in a temporary
  worktree to measure it, without touching your current work.

## Commands

Run these from the main checkout (the `drochess` folder that has `dev`):

```sh
# Start a task: new branch from dev, in a new folder
git worktree add .claude/worktrees/<name> -b task/<name> dev

# See all worktrees and their branches
git worktree list

# Check out an existing tag or commit in a temporary folder (no branch)
git worktree add --detach .claude/worktrees/old v0.1.0

# Inside the worktree folder, it's a normal git checkout
cd .claude/worktrees/<name>
git add -A
git commit -m "..."
git push -u origin task/<name>

# After the pull request is merged: update dev and clean up
cd <main checkout>
git pull                                      # update dev
git worktree remove .claude/worktrees/<name>  # delete the folder
git branch -d task/<name>                     # delete the local branch
```

Rules of thumb:

- A branch can be checked out in **one** worktree at a time. To check `dev`
  out elsewhere, use the main checkout.
- Always remove worktrees with `git worktree remove`. If you deleted a folder
  by hand, run `git worktree prune` to forget it.
- `.claude/worktrees/` is in `.gitignore`, so worktree folders are never
  committed.
- Each worktree has its own `target/` folder, so the first build in a new
  worktree compiles from scratch.

## On Windows

The same commands work in PowerShell or Git Bash with
[Git for Windows](https://git-scm.com/download/win):

```powershell
cd D:\development\personal
git clone -b dev https://github.com/TymDrogin/drochess
cd drochess
git worktree add .claude\worktrees\my-task -b task/my-task dev
code .claude\worktrees\my-task      # open the worktree in its own VS Code window
```

- Open each worktree as its own editor window. Then rust-analyzer and the
  terminal work on that task's files only.
- Windows has a 260-character path limit for some tools. If a build fails with
  a "path too long" error, enable long paths
  (`git config --global core.longpaths true`) or keep the repository close to
  the drive root.
- When Claude Code runs on your PC, it can create and use worktrees the same
  way. Ask it to do a task "in a worktree".
