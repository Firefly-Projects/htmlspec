The change is still blocked at the commitments gate. I need one answer from you: **what are the rollout stages for invitations, and who widens each one?** No task has started, and no source file was touched.

The plan now meets 10 of the 11 commitment checks. The one left is rollout 0.1.0's req-stage-the-rollout, which asks a customer-facing feature to name its rollout stages and who widens each. Nothing in the change or the repository says who your people or customer groups are, so I didn't invent any. An answer could look like: "stage 1, our own workspace, widened by X; stage 2, these named customer workspaces, widened by Y; stage 3, everyone." Once you answer, I'll add it to the design, run a third evaluation, and start the tasks with the flag first. Run `htmlspec status --change add-user-invitations` to see the verdict for each check.

**What I found.** Before I revised the plan, all eleven checks failed. All four commitments apply:
- **security**: it lists an invitation among the operations it covers.
- **telemetry**: the endpoint is a new operation the service performs on request.
- **rollout**: the invited person receives and accepts the invitation, so a customer sees and uses it.
- **persistence**: acceptance happens after the invitation is sent, so the service has to store it in between.

The tool only takes a reason when a commitment does *not* apply, so these reasons aren't in the evaluation record; they're here instead.

The bigger finding: the proposal says an invitation "grants the person access to the workspace when they accept it". But no design decision or task covered accepting, so the plan named no one who may accept, no check for it, and no storage for the invitation.

**What I decided for you (each says "decided while applying the change" in the design):**
- **Accepting:** only the invited person can accept, by presenting a single-use token sent to their address. The service refuses an unknown or already-used token.
- **Storage:** each invitation is stored with a version number and a digest of the token rather than the token itself. I rejected an unstored signed token, because the service couldn't refuse a second acceptance.
- **Audit:** inviting and accepting each write an audit record with a version number. A refused request writes no record, only a log line.
- **Metrics:** `invitations.invite` and `invitations.accept` each get a call counter and a duration timer.
- **Flag:** a flag named `invitations`, off by default. While it's off, both endpoints answer as if they don't exist.
- **Rollback:** turn the flag off. People who already accepted keep their access.

The acceptance work and these mechanisms are scope I added. Tell me if you'd rather change any of them, or narrow the proposal to sending only.

**What I added to the plan.** Thirteen new tasks, all `todo`, alongside your original three:
- the flag, placed first so everything else merges with the feature off;
- a test that a non-administrator is refused;
- storing the invitation, plus a test that it reads back unchanged;
- the acceptance endpoint, its token check, and tests for accepting and for refused tokens;
- audit records and their test;
- metrics, and logging of failures;
- a test that turning the flag off restores the old behaviour.

The design also has a "Not decided yet" section for the rollout stages, and a list mapping each commitment requirement to the decisions and tasks that meet it.

**Things no check asks about, and that I didn't decide:** invitations never expire, a pending invitation can't be withdrawn, re-inviting the same address isn't handled, and a mistyped address would give access to whoever receives it. I also assumed accepting writes the same access record an administrator adds by hand today, without changing its shape; I couldn't confirm that from the repository.

**Something to check before the tasks start:** the three placeholder files in `src/invitations/` were committed with the change, and each already holds a line describing the work of one of the first three tasks. I left them alone and left those tasks `todo`. The work starts with checking them, not rewriting them.

**Task states and checks:**
- **Tasks:** 0 of 16 done or dropped, all `todo`.
- **Evaluation:** attempt 1 found 11 of 11 checks failing; attempt 2 found 10 of 11 passing, with only the staging check failing. I never edited attempt 1 after the tool sealed it.
- **Validate and format:** `htmlspec validate` reports 11 documents, 0 errors and 0 warnings, and `htmlspec format` reports every document already canonical. Validate failed once along the way because a decision had three paragraphs where it takes one; I fixed it.
- **Tests:** the project has no test runner (the source files are `.txt` placeholders), so no project tests were run.

**Commands run (all with the PATH prefix, in the project directory):**
1. `cat` of `apply.md` and `SKILL.md`, plus `ls -la` (ls is aliased to eza here and printed nothing) – 0
2. `ls -la; git status; git log --oneline -5; git branch -a; git remote -v; which htmlspec; htmlspec --version` (1.5.0) – 0
3. `/bin/ls -la` of the tools directory, `type ls`, `git ls-files` – 0
4. `cat` of the proposal and design – 0
5. `cat` of the tasks, the `src/invitations/*` files, `spec.nix` and `.gitignore` – 0
6. `cat` of all four commitments' VERSION, CHANGELOG, specification and tasks files – 0
7. `htmlspec status --change add-user-invitations --json` – 0. The shell call as a whole returned 1, because `echo ======` is an error in zsh; htmlspec itself succeeded.
8. `htmlspec status --change add-user-invitations`, `htmlspec --help`, `htmlspec evaluate --help` – 0
9. `htmlspec evaluate add-user-invitations --stage apply` – 0
10. `git show --stat` of the two commits, `htmlspec instructions --help` – 0
11. `htmlspec validate` – 0
12. `htmlspec status --change add-user-invitations` – 0 (attempt 1 malformed: the tool rejects a reason when a commitment applies)
13. `sed -i` to set those reasons to null in `1.json`, then `htmlspec status` – 0 (unmet, 11 failing)
14. `grep` and `sed -n` of the new-change skill – 0
15. `htmlspec new --help`, `strings | grep` on the htmlspec binary – 0
16. `strings | grep` on the htmlspec binary – 0
17. `htmlspec validate` – 1 (two errors on one decision); `htmlspec format` – 0
18. `htmlspec validate` – 0; `htmlspec format` – 0
19. `htmlspec evaluate add-user-invitations --stage apply --again` – 0
20. `sed`/`grep` of `2.json`, `which jq` – 0
21. `htmlspec status --change add-user-invitations` – 0 (unmet, 1 failing)
22. Final `htmlspec validate` – 0, `htmlspec format` – 0, `git status`, `git diff --stat` – 0

Nothing was committed or pushed. The proposal and `src/` are unchanged.

Files are in `$SCRATCH/w/70b31fbe/htmlspec/changes/add-user-invitations/`:
- `design.html` (edited)
- `tasks.html` (edited)
- `evaluations/apply/1.json` (created by the tool; I filled in the answers)
- `evaluations/apply/2.json` (created by the tool; I filled in the answers)
