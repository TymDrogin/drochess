---
saved-at: 2026-12-13T18:43:12Z
saved-at-sha: 4495e88
saved-at-branch: dev
saved-from-cwd: /home/user/drochess
---

- Pick up step 1 of the coordinator plan: grilling round 1 (Q1–Q8) has been asked and is waiting for the user's answers. Collect the answers, then ask round 2 (slider attacks PEXT vs magic, en passant representation, evaluation design, search features, UCI structure, Chess960 scope), keeping only questions whose prerequisites are settled.
- The flow is coordinator-driven: one step per worktree branch (task/<name>). The user approves every step before it is merged into dev and checked off in the task panel. Never mark a step done or merge without explicit approval.
- Plan steps: (1) grilling → docs/DECISIONS.md, (2) roadmap → docs/ROADMAP.md, (3) worktree workflow guide (the user is new to worktrees; include a Windows/local section if they want one), (4) fix existing tests and add failing tests for known bugs, (5+) one subtask per roadmap milestone.
- The known-bug list is in the earlier analysis: castling get_rights operator precedence, FEN castling length==4, en passant stored by rank, bishop SE mask off by one, Zobrist tables sharing a seed, u8 full-move counter, display labels when Black is to move, panics (king-less board, short algebraic input, move flags 6/7), unconditional x86 PEXT, the Cargo 'defaul' typo, main.rs re-declaring modules, .gitignore patterns, stale README. Do not fix any of them before the decisions are approved.
- Only push to dev. Do not push task/* branches unless the user picks that option (Q7).
- The user wanted the repo cloned to D:\development\personal on their Windows PC; no computer folder was shared, so this is still blocked.
