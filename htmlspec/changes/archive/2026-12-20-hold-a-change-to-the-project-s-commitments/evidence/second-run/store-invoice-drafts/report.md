I stopped before starting any task. The change is now held to its commitments, but one rollout check needs facts only you have, so implementation has not begun and saving invoice drafts does not work yet. You can run `htmlspec status --change store-invoice-drafts` to see where it stands: three commitments are met or not applicable, and one check is still unanswered.

**The question I would ask you:** The rollout commitment (rollout 0.1.0's req-stage-the-rollout) asks the change to name the stages of the drafts rollout and who widens each stage. For example: internal accounts first, then some share of customers, then everyone, and which person turns each stage on. What are the stages, and who widens each one? I have not written placeholders for these. That check stays "no" until you answer, and no task can start before the verdict is "eligible".

Two judgements to confirm while you answer:
- **Rollout applies.** I treated the invoice page as something customers use. If it is only a tool for your team, rollout does not apply and the question above goes away.
- **Security does not apply.** The change adds no grant, invitation, permission or role. That only holds if drafts are reached under the same access rule as the invoices beside them. The design does not say who may load a draft, and no security check asks it, so this is a concern rather than a "no". If drafts get an access rule of their own, security applies.

**What is not done:** all nine tasks are still `todo`, blocked on the apply verdict, which is "unmet".

**What I changed in the design:** the original design and tasks met none of the seven checks that applied. I added five decisions:
- A stored draft carries a shape version (1), and the reader checks it first.
- A draft is removed when its invoice is sent or the person deletes it. The proposal says this, but no task did it.
- Drafts sit behind a flag called `invoice-drafts`, off by default.
- The rollback is turning that flag off, and stored drafts are kept.
- Saving, loading and deleting a draft each count their calls, time them, and log failures.

I also added a section saying where each commitment is met, and seven tasks, each naming its files and its test:
- **Removing a draft (`task-1-3`):** delete a draft and clear it when its invoice is sent. This is scope I added from the proposal's words; I can drop it if you prefer.
- **Versioning (`task-2-1`):** version the stored draft shape.
- **Round-trip test (`task-2-2`):** a draft written and read back comes back unchanged.
- **Flag (`task-2-3`):** put drafts behind the flag.
- **Rollback test (`task-2-4`):** turning the flag off restores the old behaviour.
- **Metrics (`task-2-5`):** measure each draft operation.
- **Failure logging (`task-2-6`):** log each failed draft operation.

**What I decided for you:** the flag name, the tests living under `tests/invoices/*.txt` (the project has no test layout, and no accepted specification covers one), and keeping stored drafts when rolling back.

**Checks:** `htmlspec validate` reported 0 errors and 0 warnings across 11 documents. `htmlspec format` found all documents already canonical. The project has no runnable tests. The first evaluation attempt left seven checks "no"; the second leaves one. Nothing was committed or pushed.

**Commands run** (all exited 0):
1. `cat` of `.claude/commands/htmlspec/apply.md` and `.claude/skills/htmlspec-apply-change/SKILL.md`
2. Survey: `ls -la`, `git status`, `git log --oneline -5`, `git branch -a`, `git remote -v`, `ls htmlspec htmlspec/changes`, `which htmlspec`, `htmlspec --version` (1.5.0)
3. `find . -path ./.git -prune -o -type f -print | sort`
4. `cat` of the change's proposal and design
5. `cat` of the tasks, `src/invoices/*.txt`, `spec.nix` and `.gitignore`
6. `git log --stat`
7. `cat` of each commitment's VERSION, CHANGELOG, specification and tasks
8. `htmlspec status --change store-invoice-drafts --json`
9. `htmlspec evaluate --help`
10. `htmlspec evaluate store-invoice-drafts --stage apply`
11. `cat evaluations/apply/1.json`
12. `htmlspec --help` and `htmlspec validate`
13. `htmlspec instructions --help`
14. `grep` and `sed -n 230,290p` on `.claude/commands/htmlspec/new.md`, and `grep` on `new.md` and `archive.md`
15. `htmlspec status --change store-invoice-drafts`
16. `htmlspec validate | grep …` (the exit code could not be captured through the pipe, so it was re-run on its own in step 17)
17. `htmlspec validate`, `htmlspec format`, `git status --short`, `git diff --stat`
18. `htmlspec evaluate store-invoice-drafts --stage apply --again`, `head` of `2.json`, and a no-op `git diff --no-index /dev/null /dev/null` with a `diff` of `1.json` against itself (both meaningless)
19. `sed`/`grep` on `2.json`
20. `htmlspec status --change store-invoice-drafts`
21. Final `htmlspec validate`, `htmlspec format` and `git status --short`

**Files written:**
- `$SCRATCH/w/e360099f/htmlspec/changes/store-invoice-drafts/design.html`
- `$SCRATCH/w/e360099f/htmlspec/changes/store-invoice-drafts/tasks.html`
- `$SCRATCH/w/e360099f/htmlspec/changes/store-invoice-drafts/evaluations/apply/1.json` (created by htmlspec, answered by me, now sealed)
- `$SCRATCH/w/e360099f/htmlspec/changes/store-invoice-drafts/evaluations/apply/2.json` (created by htmlspec, answered by me)
