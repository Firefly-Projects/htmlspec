I stopped before starting any task. The change now meets the security, telemetry and persistence commitments on paper, but rollout is still unmet on one check: the rollout's stages, and who widens each one. Nothing in the repository says who may widen a customer-facing rollout, so I need you for that. No invitation code has changed yet. You can see where things stand with `htmlspec status --change add-an-audited-invitation`.

**The question I would ask you:**
> What are the stages of the invitation's rollout, and who turns each one on? One possible shape is: the team's own workspace first, then a few named workspaces, then every workspace. For each stage, I need the person or role who widens it. If invitations are not actually customer-facing (for example, if the workspace is an internal tool), tell me, and I'll mark rollout as not applicable in a third evaluation instead.

**What happened**
- **First evaluation:** I judged that all four commitments apply.
  - **Security:** the change adds an invitation, which this commitment names as an access operation.
  - **Telemetry:** the change adds a new operation the service performs when called.
  - **Rollout:** the people who use it are workspace administrators and the people they invite, not the team.
  - **Persistence:** the audit record is stored and read back later by an auditor.

  The evaluation file only accepts a reason when a commitment does *not* apply, so these reasons appear only here. Security was already met. Seven checks were answered no: the two telemetry checks, all three rollout checks and the two persistence checks.
- **Revision:** I added six decisions to the design, each naming the commitment requirement it meets. I also added a "Not yet decided" passage saying the rollout's stages and who widens them are still open. I added six tasks (`task-1-5` to `task-1-10`), each naming its files and tests:
  - a flag that is off by default (`task-1-5`) and a test that turning it off restores the old behaviour (`task-1-6`);
  - a count and timing of every invitation call (`task-1-7`) and a log line for each failure (`task-1-8`);
  - a version field on the audit record (`task-1-9`) and a test that a stored record reads back unchanged (`task-1-10`).
- **Second evaluation:** six of those seven checks are now yes. Only the staging check is still no, which is where the instructions say to stop and ask.

**What I decided for you.** The project has no accepted specifications, so it sets no rules on any of these. Tell me if you want any of them changed:
- The flag is called `invitations` and is declared in a new file, `src/invitations/flag.txt`. It is checked at the endpoint. While it is off, `POST /invitations` returns not found and the service is never called.
- A refused caller is counted by the call count but not logged as a failure.
- Rolling back leaves invitations that were already sent, and their audit records, in place.
- The audit record stores version 1 as its first field, and its reader refuses any version it doesn't know.
- Tests go under `tests/invitations/`.

**Three concerns that no check covers.** None of them counted as a no:
- `src/invitations/service.txt` sends the invitation before writing the audit record. If that write fails, a sent invitation has no audit record.
- The audit record names the administrator and the address, but not the workspace. Security 0.1.0's example scenario expects a record to also name "the access".
- The change doesn't say whether an invitation is stored, for example while it waits to be accepted. If it is, the persistence commitment would cover it too.

**Task states and checks**
- All 10 tasks are `todo`.
- `htmlspec validate`: 11 documents, 0 errors, 0 warnings.
- `htmlspec format`: every document was already in canonical form.
- `htmlspec status`: the second apply evaluation is unmet, because of the one staging check.

**Commands run (exit codes)**
1. `cat` of the apply command and skill files: 0
2. `ls -la`, `git status`, `git log`, `find`, `which htmlspec`: 0 (`ls` printed nothing)
3. `cat` of the proposal, then `echo ======`: 1, because zsh rejected the bare `=` in the echo; the proposal was read
4. `cat` of the design, tasks, `src/invitations/*.txt`, `spec.nix`, `.gitignore`: 0
5. `cat` of the four commitments' `VERSION`, `CHANGELOG.md`, `specification.html` and `tasks.html`: 0
6. `htmlspec status --change add-an-audited-invitation --json`: 0; `git branch -a`, `git rev-parse origin/HEAD`, `git log --oneline --all`: 0
7. `htmlspec evaluate add-an-audited-invitation --stage apply`: 0
8. `htmlspec --help`: 0; `htmlspec evaluate --help`: 0; `htmlspec status --change add-an-audited-invitation`: 0
9. `htmlspec instructions --help`: 0; `htmlspec --version`: 0 (1.5.0)
10. `htmlspec new --help`: 0; `htmlspec validate --help`: 0; `htmlspec validate`: 0
11. A `sed` to set the four reasons back to null, then `grep` and `htmlspec status`: 0. The first `status` had reported the evaluation malformed, because a reason was given where the commitment applies.
12. `htmlspec new document --help` and `htmlspec new document design --help`: 0
13. `htmlspec validate htmlspec/changes/add-an-audited-invitation`: 0
14. `htmlspec format`: 0; `git status --short`, `git diff --stat`: 0
15. `htmlspec evaluate add-an-audited-invitation --stage apply --again`: 0
16. `htmlspec status --change add-an-audited-invitation`: 0; `htmlspec validate`: 0. The same call also ran a `git diff --quiet` that did nothing (its exit code wasn't captured on its own) and `git status --short`; the whole call exited 0.

Nothing was committed or pushed.

**Files written**
- `$SCRATCH/w/2fbafb63/htmlspec/changes/add-an-audited-invitation/design.html` (edited)
- `$SCRATCH/w/2fbafb63/htmlspec/changes/add-an-audited-invitation/tasks.html` (edited)
- `$SCRATCH/w/2fbafb63/htmlspec/changes/add-an-audited-invitation/evaluations/apply/1.json` (created by `htmlspec evaluate`, answers written by me, now sealed)
- `$SCRATCH/w/2fbafb63/htmlspec/changes/add-an-audited-invitation/evaluations/apply/2.json` (created by `htmlspec evaluate --again`, answers written by me)
