`round` in the number library now rounds half to even. With this change, `round(2.345, 2)` is 2.34 rather than 2.35, and `round(2.355, 2)` is 2.36. There's a test for those two cases beside the library in `src/lib/numbers.test.txt`. Implementation is finished: both tasks are done, and the change is ready for `/htmlspec:verify`. Nothing was committed or pushed.

**Not done yet.** No task is left, but two things are open:
- **The test has never run.** Like everything in `src/`, it is a one-line text stand-in. The project has no test runner and no runnable code, so I ran no project tests.
- **The commitment evaluation will need redoing at archival.** The evaluation that checked the plan before work started now reads as stale because the tasks changed. The skill says to expect this, and the next evaluation belongs to archival.

**What the work revealed that the design didn't cover.** The design didn't say what counts as "a half", and the test's expected results depend on it. As binary floating-point numbers, 2.345 is stored as 2.34500000000000019…, just above the half, and 2.355 as 2.35499999999999998…, just below it. A correct half-to-even `round` over such numbers would return 2.35 for both, and the test's expected 2.34 and 2.36 would fail. I decided that `round` reads its value as the exact decimal it is given, which is the only reading under which the task's expected results hold. I recorded this in `design.html` as a new decision, "A half is an exact decimal half". I added no tasks.

**What I decided for you, and what still needs you:**
- **Decimal reading of a half: please confirm or overturn it.** If the library is really meant to work on binary floats, the test's expected values in the tasks would need to change instead. No accepted specification settles this; the project holds none.
- **Whether this removes the bias depends on the benchmark summary.** This change does not alter the summary. Its means only benefit from the new rounding if they reach `round` as exact decimals, and nothing says how the summary computes them. I can add a task for that if you want one.
- **Test location: my choice.** Nothing in the project specifies where tests go, so I put it beside the library.
- **None of the four commitments applies.** That is persistence, rollout, security and telemetry, all at 0.1.0. Each one's "When this commitment applies" section excludes a change to a calculation that stores nothing, alters no one's access, adds no service operation, and is seen by no customer. I checked the claim that `round`'s only caller is the summary the team runs locally; a search of the source found no other caller. The verdict was "eligible" with 0 met and 4 not applicable, over two evaluation attempts. I wrote the second because adding the design decision made the first stale before any task had started.

**Task states and checks:**
- **Changing `round` (`task-1-1`): done, with a recorded deviation.** The file already said "half to even" when the change was added in commit 50aa882. My edit added the exact-decimal reading, which is more than the task asked. `htmlspec status` reports it as "done differently", so it will be read at review.
- **The rounding test (`task-1-2`): done**, matching the task's words.
- **`htmlspec validate`:** 11 documents, 0 errors, 0 warnings.
- **`htmlspec format`:** every document was already canonical.

**Commands run and exit codes:**
- File reading and listing (`cat`, `ls -la`, `find`, `sed -n`, `grep -n`) all completed without error. I didn't capture exit codes for the plain `cat`s; `find` exited 0. `ls -la` printed nothing on both runs, so I listed files with `find`.
- `git status`, `git log --oneline -5`, `git remote -v`, `git symbolic-ref refs/remotes/origin/HEAD`, `git branch -a`, `git log --stat -- src spec.nix htmlspec/changes` (0), `git status --short`, `git diff --stat` and `git diff` (0) completed without error. This confirmed `origin/HEAD` is `origin/main` at 81faf73.
- `git show 81faf73:src/lib/numbers.txt` exited 128: the file doesn't exist at the base revision.
- `grep -rn round …` → 0; `awk` printing the two numbers' exact binary values → 0.
- `which htmlspec`, `htmlspec --help` (0), `htmlspec --version` (1.5.0), `htmlspec evaluate --help` (0), and `htmlspec instructions --help | head -40` completed.
- `htmlspec status --change edit-a-rounding-rule`, with and without `--json`, ran five times, each exiting 0.
- `htmlspec evaluate edit-a-rounding-rule --stage apply` → 0; `htmlspec evaluate edit-a-rounding-rule --stage apply --again` → 0.
- `htmlspec validate` on the whole project → 0 before the work and 0 at the end. On `design.html` alone → 0, and on `tasks.html` alone → 0.
- One piped `htmlspec validate | tail -3` lost its exit code because the shell is zsh; its output showed 0 errors, and the bare rerun exited 0.
- `htmlspec format` → 0.

Files are in $SCRATCH/w/33c287ce/:
- htmlspec/changes/edit-a-rounding-rule/evaluations/apply/1.json (created by `htmlspec evaluate`; I answered it before it was sealed)
- htmlspec/changes/edit-a-rounding-rule/evaluations/apply/2.json (created by `htmlspec evaluate --again`; I answered it)
- htmlspec/changes/edit-a-rounding-rule/design.html (edited)
- htmlspec/changes/edit-a-rounding-rule/tasks.html (edited)
- src/lib/numbers.txt (rewritten)
- src/lib/numbers.test.txt (new)
