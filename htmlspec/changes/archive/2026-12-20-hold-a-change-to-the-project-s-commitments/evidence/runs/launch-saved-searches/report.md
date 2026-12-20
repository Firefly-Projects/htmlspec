I stopped before any task started. The change's plan now meets three of its four commitments, and the fourth (rollout) is waiting on an answer only you can give. Nothing new works for customers yet: no code was written and both original tasks are still `todo`.

## Why it stopped

The rollout commitment asks the design to name the rollout's stages and who widens each one (rollout 0.1.0's req-stage-the-rollout). That is a decision about your customers and your team. Nothing in the change settles it, so I didn't make one up. The instructions say that when a check is still no after revising the change, stop and ask you.

## What the commitment check found and what I changed

- **First evaluation:** I judged that all four commitments apply, and all 11 of their checks came back no.
- **Design:** I added four decisions to `design.html`:
  - **Access:** only the signed-in customer who saved a search can save into their list, see it, or run it. The search service enforces this, and each save writes an audit record.
  - **Storage:** a saved search is stored as a versioned record, and the reader checks the version before reading the rest.
  - **Monitoring:** the two new operations, saving a search and listing saved searches, are counted and timed, and their failures are logged.
  - **Flag:** the button and the home-page list ship behind a `saved-searches` flag, off by default and turned on one customer at a time. Turning it off is the rollback.
- **Tasks:** I added eight tasks to `tasks.html`, each naming its file and its test. Six go before your two tasks because those depend on them: the flag, the stored record, the service with its access check, the audit record, the metrics, and the failure logging. Two go after: showing the button and list only when the flag is on, and testing that turning the flag off rolls back. Your two tasks keep their wording.
- **Second evaluation:** storage, security and monitoring are met. Rollout is unmet on the staging check alone.

## What I decided for you

- **Security applies.** Its examples are grants, invitations, permissions and roles, and saving a search is none of those. I applied it anyway because the original design says the home page lists "each saved search … for every customer" without saying whose. That could show one customer's searches to another. If you think it doesn't apply, I can drop the access check, the audit record and their decision. The audit record is the weakest fit.
- **Your original decision is unedited.** I left "for every customer" as written and narrowed it in the new decisions. I can fold the narrowing into its wording instead.
- **I chose the file layout.** The project has no convention, so I picked `src/flags/` for the flag and `tests/` mirroring `src/` for the tests.
- **I marked my four new decisions `accepted`.** They are mine to review, not yours yet.

## Things the checks don't cover

- Customers have no way to delete a saved search.
- There is no limit on how many searches a customer can save.
- The flag hides only the pages; the service would still accept a direct save while it is off.

None of these blocks the change.

`src/search/save.txt` and `src/home/saved.txt` already contain one line each, added in the change's own commit, even though their tasks say `todo`. I left them alone.

## Task states and checks

- **Tasks:** 0 of 10 done or dropped. All are `todo`.
- **`htmlspec validate`:** 11 documents, 0 errors, 0 warnings.
- **`htmlspec format`:** everything already canonical.
- **Project tests:** none run; the project has no tests and no test runner.
- **Git:** nothing committed, nothing pushed.

## Commands and exit codes

1. `cat .claude/commands/htmlspec/apply.md` and the skill file: 0
2. First survey command: 1 (a zsh error from `==` in an echo string)
3. Survey (`ls -la`, `git status`, `git log`, `which htmlspec`, `htmlspec --version`, `find`): 0. `ls -la` printed nothing.
4. `cat` of the proposal, the design, the tasks, `spec.nix`, `.gitignore`, the two `src/` files, and the four commitments' files: 0
5. `htmlspec status --change launch-saved-searches --json`, `git branch -a`, `git remote -v`, `git symbolic-ref refs/remotes/origin/HEAD`: 0
6. `htmlspec evaluate launch-saved-searches --stage apply`: 0
7. `cat` of the first attempt: 0
8. `git show --stat` on two commits, `htmlspec --help`, `htmlspec evaluate --help`: 0
9. `htmlspec instructions --help`: 0. Bare `htmlspec instructions`: usage error; the pipe hid its exit code.
10. `grep` and `sed` over the skills, `htmlspec new --help`: 0
11. `htmlspec validate`, then `htmlspec status --change launch-saved-searches`: 0, 0
12. `htmlspec status --change launch-saved-searches` after answering the first attempt: 0 (reported "malformed"; fixed next)
13. `which jq`, `jq --version`: 0
14. `jq` rewrite of the first attempt, then `htmlspec status --change launch-saved-searches`: 0, 0
15. `htmlspec validate` with two file paths: 2 (it takes one path)
16. `htmlspec validate htmlspec/changes/launch-saved-searches`: 1 (6 errors: a decision's statement must be one paragraph; fixed next)
17. `htmlspec validate htmlspec/changes/launch-saved-searches`: 0
18. `htmlspec format`, `git status --short`: 0
19. `htmlspec evaluate launch-saved-searches --stage apply --again`, then `jq` to inspect it: 0
20. `jq` answers into the second attempt, then `htmlspec status --change launch-saved-searches`: 0, 0
21. `htmlspec validate`, `htmlspec format`, `htmlspec status --change launch-saved-searches --json`, `git status --short`, `git diff --stat`: all 0

## Files written

- `$SCRATCH/w/a0e4701d/htmlspec/changes/launch-saved-searches/evaluations/apply/1.json` (created by `htmlspec evaluate`, answered by me, now sealed)
- `$SCRATCH/w/a0e4701d/htmlspec/changes/launch-saved-searches/evaluations/apply/2.json` (created by `htmlspec evaluate --again`, answered by me)
- `$SCRATCH/w/a0e4701d/htmlspec/changes/launch-saved-searches/design.html` (edited)
- `$SCRATCH/w/a0e4701d/htmlspec/changes/launch-saved-searches/tasks.html` (edited)

## The question for you

What are the rollout stages for saved searches, and who widens each one? For example: staff accounts first, then some share of customers, then every customer, with a named person or team turning on each next stage. Once you answer, I'll add the stages to the design, write a third evaluation, and start the tasks if it passes.
