# Decision: subagents don't run git (2026-11-07)

Ruled by Ben on 2026-11-07: "I'm not sure I want them having git if they don't need it."

**What happened.** The delegation template (`project/agents/delegation.md` ▸ Briefing template) opens every brief with a git sync (`git merge --ff-only main`). In this repo a worktree subagent couldn't run any git. The sandbox can't read `~/.gitconfig`. The worktree-isolation check refuses a `GIT_CONFIG_GLOBAL=…` or `HOME=…` prefix. And the auto-mode classifier refused the unsandboxed retry that `project/agents/harness.md` prescribes ([gotchas.md](gotchas.md), two `rule:` entries of 2026-11-07).

**Ruling.** Subagents don't get git, because they don't need it:
- they never commit (a shared rule already);
- their base is the commit the integrator made just before dispatch, since a harness worktree branches from local HEAD;
- the integrator produces their diff when it snapshots the worktree and squashes it onto `main` (`delegation.md` ▸ Workflow, step 7).

So briefs in this repo omit the sync preamble and every git line. An agent that needs history reads files, or the integrator puts what it needs in the brief. A lone agent with no parallel work may edit the main checkout instead of a worktree; the integrator then reviews `git diff` there.

**Not ruled:** granting git through sandbox or permission settings. That stays Ben's call. `~/.gitconfig` can hold credential settings, which is part of why the sandbox denies it.
