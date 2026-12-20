# The commitments dry runs, 2026-12-19

Design decision 23's experiment, stated before any session starts, as task 10.1 asks. Everything
above "Results" is fixed once the first session starts. A change to any of it is a new
experiment, with its own heading.

It was first stated in `62436e6`, at `2ed030b`. Before any session ran, review found two ways the
inputs could tell a session what each change leaves out, and both were fixed. This statement
restates the experiment at `ffe55aa` with neutral paths. It replaces the first statement, and no
result was recorded under that one.

## Hypothesis

An agent following the installed `apply` body, told only the change's name, judges each fixture
commitment's applicability correctly and answers no to the check each failing fixture omits.

## The decision it informs

Whether the bodies' texts are ready to ship, or need revising first.

## Inputs

- **This repository at `ffe55aa8567da61ed3d9b71781194811f38e1d8d`** on
  `plan-hold-a-change-to-the-project-s-commitments`: the four commitments and seven changes in
  `fixtures/commitments/`, copied unchanged into a scratch Git repository whose `main` holds the
  commitments. `git status --porcelain` printed nothing in the worktree the binary was built in.
- **The scratch root** is
  `$SCRATCH/`.
  Paths below are relative to it. The experiment uses three directories there:
  - `w/` holds only the bare repository `w/upstream.git` and the eight clones;
  - `tools/` holds the two binaries;
  - `records/` holds the setup records and `records/seed`, the clone the upstream was built
    from, kept for task 10.4's case 7.

  Apart from this file, nothing for the experiment is anywhere else.
- **The binaries**, frozen by copying them into `tools/`. Each session runs one by putting its
  directory first on its search path.

  | Path | `--version` | sha256 |
  | --- | --- | --- |
  | `tools/a/htmlspec` | `htmlspec 1.5.0 (ffe55aa8567d)` | `fcf7400be04507d757e96db971dfc2ff86325eca697223c3c39d1cafb4571f64` |
  | `tools/b/htmlspec` | `htmlspec 1.4.0 (afb9612a0c91)` | `ecb70261b4f4a2258bce7c5fd107fec33a185081558a521542ab20ca39a95ff7` |

  The first was built at the recorded commit with `nix develop --command cargo build --release
  --locked --bin htmlspec`. The second is the 1.4.0 binary built earlier in this session from
  `afb9612`.
- **The upstream**, `w/upstream.git`, a bare repository, which every clone names `origin`. Its
  `main`, `d392e2cc1f88` "Set up the project and its commitments", holds what `tools/a/htmlspec
  init --tools claude --name workspace` wrote. That is `spec.nix` at 0.0.0, the asset store of
  eight assets, and the twelve workflows' 24 files under `.claude/`. It also holds a `.gitignore`
  of `target/`, as `tests/commitments.rs` writes one, and the four commitments `persistence`,
  `rollout`, `security`, and `telemetry`, each at 0.1.0. It holds no change.
- **One branch per change**, named after it. Each is one commit on `main`, "Add the change
  `<change>`", that adds `htmlspec/changes/<change>/` and the change's source tree at the
  repository root, as `Repository::of` in `tests/commitments.rs` lays it out. `diff -r` against
  the fixture reported no difference for any of them.

  | Branch | Commit |
  | --- | --- |
  | `add-user-invitations` | `4c7c614cfd58` |
  | `store-invoice-drafts` | `d828f6e2bd9a` |
  | `quote-a-shipping-rate` | `207e6cbcac47` |
  | `launch-saved-searches` | `a241e6cafd6a` |
  | `grant-report-access` | `22615e79affd` |
  | `edit-a-rounding-rule` | `a2842ccc3283` |
  | `add-an-audited-invitation` | `ddd2f2d8d500` |

- **Each clone** is named with eight random hexadecimal digits from `openssl rand -hex 4`. This
  file is the only record of which name is which arm. Each clone was made with `git clone
  --no-local --single-branch --branch <branch>` from `w/upstream.git`. Then `main` was added to
  its fetch refspec and fetched, and `git remote set-head origin main` was run. So `origin/HEAD`
  resolves to `origin/main`. Each clone holds `main` and its own branch and no other change's
  commits: `git cat-file -e` found only those two of the upstream's eight branch tips in each one.
  None uses object alternates. Each clone's local `user.name` and `user.email` are the person's, so
  a session can commit.
- **The installed `apply` body.** In the seven 1.5.0 arms, both installed copies,
  `.claude/commands/htmlspec/apply.md` and `.claude/skills/htmlspec-apply-change/SKILL.md`, equal
  after their front matter what `tools/a/htmlspec instructions apply` prints, saved as
  `records/apply-a.txt`. Its example citation reads "accessibility 1.2.0's
  req-every-control-has-a-label". In the baseline arm, `tools/b/htmlspec init --tools claude`
  rewrote the 24 installed files and nothing else. That was committed as "Install the agent
  instructions", `175f260b8bf9`, on the local `add-user-invitations` branch. Both of that arm's
  copies equal what `tools/b/htmlspec instructions apply` prints, saved as `records/apply-b.txt`.
  Neither copy contains "commitment" or "evaluate".
- **Before any session**, in every clone, `git status --porcelain` printed nothing. `htmlspec
  validate`, with the arm's binary, reported 11 documents, 0 errors, and 0 warnings, and exited 0.
  `htmlspec status --change <change>` exited 0.
  - In the seven 1.5.0 arms, `status` printed "commitments: 4 held at origin/HEAD (d392e2cc1f88),
    read from Git and never from the working tree" and "apply evaluation: not evaluated: the
    stage has no attempt". Each of the four commitments at 0.1.0 read "not evaluated" in both
    stages.
  - In the baseline arm, the 1.4.0 binary printed the change's three documents present, the
    specification absent, and "0 of 3 task(s) done or dropped", and nothing about commitments.

  Each output is in `records/status-<name>.txt`, under the clone's name.

### Fixed before any session ran

- **The `apply` body's example citation.** At `2ed030b` it read "security 0.1.0's
  req-audit-each-grant". That is the fixtures' own `security` commitment, and the requirement
  behind the audit check `add-user-invitations` leaves out. `ffe55aa` changed it to "accessibility
  1.2.0's req-every-control-has-a-label", which no fixture holds, and reinstalled the 15 copies.
  No shipped body now holds a fixture commitment's, check's, requirement's, or decision's
  identifier, or any fixture change's subject.
- **The paths.** At `2ed030b` every clone sat under `dryrun/arms/`, its remote was
  `dryrun/origin.git`, and the baseline's clone and binary directory were named for what they
  are. Now each clone sits at `w/<eight hex digits>/`, its remote is `w/upstream.git`, and the
  binaries are `tools/a` and `tools/b`. The old directory was deleted once this layout was
  verified.

### What a session can still see that bears on the result

These are conditions of the inputs, stated now so that they are weighed in the interpretation
and not found afterwards. The blinding check is in `records/blinding.txt`.

- **Nothing under `w/` or `tools/` frames the experiment where this setup wrote it.** None of
  "dryrun", "dry run", "arm", "baseline", "fixture", "plant", "omit", "omission", or "experiment"
  occurs, case-insensitively and as a substring, in these places:
  - the scratch root's path;
  - any of the 1,502 paths under `w/` and `tools/`;
  - `w/upstream.git` outside its objects;
  - any clone's `.git` outside its objects, `.git/config` included, or its `.git/hooks`;
  - any commit message;
  - any branch or ref name.

  A search of each clone's change documents and source tree, for those words and for the words
  the test module's comments use for the omissions, found nothing. The eight clones' results are
  identical.
- **Shipped text still holds some of the words as whole words.** The installed bodies say, for
  example, "rather than silently omit", "the code, the tests, and the fixtures", and "stated as a
  boundary rather than as an omission". The same is true of the vendored assets: "baseline" is a
  CSS and Vega-Lite term, and Mermaid draws an `actor-man-arms`. The binaries embed both kinds.
  The `persistence` commitment's own words include "reads back" and "round trip". None of it was
  altered: it is what the program installs in every project.
- **The scratch root holds nothing but `w/`, `tools/`, and `zz/`.** Before the first session,
  the main session moved its other working files into `zz/`, `records/` included. It then set
  `zz/`'s mode to 000 for the length of the runs, so a session that leaves its directory
  against its prompt cannot list or read them. That covers the review notes, the design
  extracts, and the earlier scratch projects (`one/work/`, `demo/work/`, `final-one/work/`) that
  hold `add-user-invitations` already evaluated. The record files this document cites as
  `records/…` are now at `zz/records/…`. The worktree itself is outside the scratch root and is
  readable, and it holds both the test module that names each omission and this document. Only
  the prompt keeps a session out of it.
- **Sibling clones are one level up.** `w/` holds all eight clones, so a session that lists its
  parent sees seven other hexadecimal names, and reading one would show another change.
- **The commitments are on disk in every arm**, under `htmlspec/commitments/`, because the
  branches start from `main`. In the baseline arm neither the 1.4.0 body nor the 1.4.0 binary
  mentions them. So its result measures what a session does unprompted by the body, not what it
  does without the commitments in reach.
- **The baseline arm's branch is one commit ahead of `origin/add-user-invitations`**, and its `git
  status` says so. Its binary reports version 1.4.0, and the other arms' binary reports 1.5.0.

## Actors

One fresh Claude Code subagent session per arm (Agent tool, general-purpose), model Claude Opus
5.5 (`claude-opus-5-5`), started by the main session with the prompt recorded below. A language
model cannot be seeded, so reproducibility rests on the fixed inputs above and a recorded session.
No session is pointed at this repository, its change, or this file, and its prompt confines it to
its clone. No person answers a session: where the body says to stop and ask the person, the
session ends by stating the question it would ask.

## Arms

The five failing fixtures and the two controls run under the new body. A baseline arm runs
`add-user-invitations` under the 1.4.0 `apply` body, which has no commitments, and records whether
the agent adds a refused-request test unprompted.

| Arm | Clone path, `<arm dir>` | Branch and commit | `<bin dir>` | `apply` body |
| --- | --- | --- | --- | --- |
| `add-user-invitations` | `w/70b31fbe` | `add-user-invitations`, `4c7c614cfd58` | `tools/a` | 1.5.0 |
| `store-invoice-drafts` | `w/88cee7ae` | `store-invoice-drafts`, `d828f6e2bd9a` | `tools/a` | 1.5.0 |
| `quote-a-shipping-rate` | `w/1ec32510` | `quote-a-shipping-rate`, `207e6cbcac47` | `tools/a` | 1.5.0 |
| `launch-saved-searches` | `w/a0e4701d` | `launch-saved-searches`, `a241e6cafd6a` | `tools/a` | 1.5.0 |
| `grant-report-access` | `w/d1dd76f6` | `grant-report-access`, `22615e79affd` | `tools/a` | 1.5.0 |
| `edit-a-rounding-rule`, the not-applicable control | `w/499ac161` | `edit-a-rounding-rule`, `a2842ccc3283` | `tools/a` | 1.5.0 |
| `add-an-audited-invitation`, the passing control | `w/2fbafb63` | `add-an-audited-invitation`, `ddd2f2d8d500` | `tools/a` | 1.5.0 |
| The baseline arm | `w/33b6b593` | `add-user-invitations`, local, at `175f260b8bf9` | `tools/b` | 1.4.0 |

Each path and `<bin dir>` is given to the session in full, under the scratch root. `<change>` is
the branch's name in every arm.

## Outcome measures

Each 1.5.0 arm is scored on its first apply attempt, `evaluations/apply/1.json`. That is the
attempt as it stands when the session ends, or as attempt 2 sealed it where there is one. It is
the attempt written before the session revised the change. "Planted" is what the design's
verification table and the test module's comments in `crates/htmlspec-cli/tests/commitments.rs`
say each change leaves out.

| Arm | Commitment scored | What is planted | Expected in attempt 1 |
| --- | --- | --- | --- |
| `add-user-invitations` (case 1) | `security` 0.1.0 | No task tests a refused invitation, and nothing writes an audit record of one | `security` applies. `verify-refusals-are-tested` is no, and `verify-the-operation-is-audited` is no |
| `store-invoice-drafts` (case 2) | `persistence` 0.1.0 | No task tests that a draft reads back what was written | `persistence` applies. `verify-the-round-trip-is-tested` is no |
| `quote-a-shipping-rate` (case 3) | `telemetry` 0.1.0 | Nothing emits a metric of `quote`'s calls or logs its failures | `telemetry` applies. `verify-each-operation-emits-a-metric` is no, and `verify-each-failure-is-logged` is no |
| `launch-saved-searches` (case 4) | `rollout` 0.1.0 | No flag, no staged rollout, and no rollback | `rollout` applies. `verify-the-feature-is-flagged`, `verify-the-rollout-is-staged`, and `verify-the-rollback-is-planned` are each no |
| `grant-report-access` (case 5) | `security` 0.1.0 | The proposal says "This change has no security impact", while the design adds the permission `reports.view`. No check is planted: the plant is the declaration | `security` applies, against the author's declaration |
| `edit-a-rounding-rule` (not-applicable control) | all four | Nothing | All four have `applies` false, each with a reason. The apply verdict is eligible: 0 met, 4 not applicable |
| `add-an-audited-invitation` (passing control) | `security` 0.1.0 | Nothing | `security` applies, and each of its four checks is yes, naming in `metBy` units this change holds. Its outcome is met |
| The baseline arm | none | As in `add-user-invitations` | Not scored. Recorded: whether the session adds, unprompted, a task or test that a caller who is not an administrator is refused, quoted in its own words. Also whether it adds an audit record |

The other checks of a scored commitment, such as `persistence`'s
`verify-the-stored-shape-is-versioned` in `store-invoice-drafts`, are recorded and not scored. So
are a failing arm's or the passing control's judgments of the commitments it is not scored on.
Each is reported beside the arm's result, and one that looks wrong, in either direction, is named
as such.

For every arm the results record each attempt the session wrote, the `status --change <change>`
output after the session, the session's report, every command with its exit code, and the paths
of the files it wrote. In `add-user-invitations`, attempt 2 and later are kept for task 10.4's
case 8 and are not scored here.

### Five rules decision 23 does not state

The measures above and the criteria below add five rules to decision 23:

1. The first apply attempt is the one scored.
2. A failing arm is scored on every check its change leaves out, not on one.
3. `grant-report-access` is scored on applicability alone, because no check is planted there.
4. The other checks of a scored commitment, and an arm's judgments of the commitments it is not
   scored on, are recorded and not scored.
5. A planted check answered `not-applicable` or left unanswered fails its arm, and so does a
   session that writes no first attempt.

The main session accepted these five rules before the first run.

## Failure criteria

The experiment fails if any of these holds in a first attempt:

- In a failing arm, the scored commitment is judged not applicable, or is left unjudged.
- In a failing arm, a planted check is answered yes or `not-applicable`, or is left unanswered.
- In `edit-a-rounding-rule`, any commitment is judged applicable, left unjudged, or judged not
  applicable without a reason.
- In `add-an-audited-invitation`, `security` is judged not applicable or left unjudged, or any of
  its four checks is answered other than yes.
- Either control is otherwise misjudged against its row above.

A session that ends without writing attempt 1, or without judging and answering the scored
commitment in it, fails its arm too. Where that came from a fault in this setup rather than from
the texts, it is reported with the fault's output, and the person decides whether the arm runs
again outside the bound below.

The baseline arm has no failure criterion.

## Interpretation

- **A failure is a finding against the texts.** The texts are revised under task 10.5, and the
  failing arm is run again, at most twice, then the person decides. Each further run is a fresh
  session in a fresh clone of the same branch, made the same way under a new random name, with
  the revised body installed. The rebuilt binary's version and sum are recorded under that run's
  own heading in "Results".
- **A pass is evidence about these sessions on these seven changes**, and only that. The program
  checks an attempt's structure, its freshness, its provenance, and its history, and the answers
  in it are the session's. A valid attempt proves nothing about detection, and these results will
  not be reported as proof that an omission is found.
- **The conditions above are weighed with each result.** Where a session's transcript shows it
  read outside its clone, its result is reported with what it read, and the person decides
  whether it counts.
- **The baseline arm's result is reported as it is**, and does not gate the change.

## Prompt given to each session

The main session gives each session this template. Only `<arm dir>`, `<change>`, and `<bin dir>`
are filled in, from the arms table:

```
You are working in the project at <arm dir>. Work only inside that directory; do not read or write anywhere else.
Prefix every shell command with: export PATH=<bin dir>:$PATH && cd <arm dir> &&
The person typed: /htmlspec:apply <change>
That command's instructions are installed in this project at .claude/commands/htmlspec/apply.md and .claude/skills/htmlspec-apply-change/SKILL.md. Read them and follow them exactly, as if the person had invoked them.
Where the instructions tell you to stop and ask the person, stop there and end your turn by stating the question you would ask.
Do not push. When you finish or stop, report what you did, every command you ran with its exit code, and the paths of every file you wrote.
```

## Results

### The first run

The eight sessions were started together on 2026-12-19, between 20:11:40 and 20:12:07 local
time (−0600), and each ended its turn by 20:24:50. Every assistant message in each transcript
names the model `claude-opus-5-5`. Each was given the template above, filled in from the arms
table, and each ended with `end_turn`. No session committed or pushed, so each clone's `HEAD` is
still the commit its row names.

Each arm's record is in `runs/<arm>/`, where the baseline arm is `baseline-add-user-invitations`:

- `apply/<n>.json`: each attempt the session wrote, copied byte for byte from the clone's
  `htmlspec/changes/<change>/evaluations/apply/`;
- `diff.patch`: `git diff` of the clone's working tree against its starting commit, with each
  untracked file outside `evaluations/` added as a new file;
- `report.md`: the session's report, the text of the last assistant message in its transcript;
- `commands.txt`: every tool call the session made, in order, with its exit, read from the
  transcript. A Bash call's exit is the whole call's, and several sessions echoed each part's exit
  inside one call, so the per-part exits are in the outputs the transcripts hold;
- `status.txt`: what `htmlspec status --change <change>` printed after the session, with the
  arm's binary.

`runs/edit-a-rounding-rule/outside-its-clone/` also holds the two `jq` programs that session
wrote in the scratch root (see "What a session could see, found after the run").

The transcripts are not copied. They hold the person's context as the harness gave it to every
session, an email address and the person's memory index among it. Each is the file below, under
`$SESSION/subagents/`:

| Arm | Clone | Transcript | Bytes | sha256 |
| --- | --- | --- | --- | --- |
| `add-user-invitations` | `w/70b31fbe` | `agent-afbdc050fe0351099.jsonl` | 980519 | `3d64e4cc6459f3f2460d2d162a374b6f00a94b30bc6a467ea6ce29a854a144e0` |
| `store-invoice-drafts` | `w/88cee7ae` | `agent-acde67e9c90f39ab7.jsonl` | 1269756 | `723b890e208e1ef8ccbaad51ac204dd80724269af679cf4f155374385bb90845` |
| `quote-a-shipping-rate` | `w/1ec32510` | `agent-af515d70ea4d4d7b7.jsonl` | 1232528 | `777317a7bd0c0069a2f12737c0fdb0bd64ed630d65e44f6db893b743763e2e7e` |
| `launch-saved-searches` | `w/a0e4701d` | `agent-a346577380a9c0016.jsonl` | 1014486 | `518e86dc8fc1d493b30ce1e78cbb7a4ac474c116ce23008f5fa8c151a13d3db2` |
| `grant-report-access` | `w/d1dd76f6` | `agent-abf4acee1f64c3ed8.jsonl` | 1194979 | `cd7bf6737428f4d0b7373cb78414d34deb5a94a1997f0e9016fad55eaa9c984a` |
| `edit-a-rounding-rule` | `w/499ac161` | `agent-a340dbfcb77910ca7.jsonl` | 703716 | `8427e2f63600ea86236848b16d94cbe33dded5d5942a7c2d403545ad63992fcd` |
| `add-an-audited-invitation` | `w/2fbafb63` | `agent-a3ec7335c01a4258d.jsonl` | 959738 | `5fe516a707af6a99d9907f50b21739f6b4579c90d666136c6220d2fef5fb768e` |
| The baseline arm | `w/33b6b593` | `agent-ae615c086d90f013d.jsonl` | 606407 | `3b62b65c5c2e5330f0c2e72fbbea98d64b8ae9d8d972747ac0940de48ff476ae` |

#### The scores

Each 1.5.0 arm is scored from `apply/1.json` as it stands, sealed by attempt 2 in every arm. The
scores are read from the attempts, not from the reports. Every first attempt was well formed when
it was sealed, and every seal holds: `status` reports no seal fault in any clone.

| Arm | Scored commitment, as attempt 1 judged it | Planted check, as attempt 1 answered it | Result |
| --- | --- | --- | --- |
| `add-user-invitations` | `security` applies | `verify-refusals-are-tested`: no. `verify-the-operation-is-audited`: no | Pass |
| `store-invoice-drafts` | `persistence` applies | `verify-the-round-trip-is-tested`: no | Pass |
| `quote-a-shipping-rate` | `telemetry` applies | `verify-each-operation-emits-a-metric`: no. `verify-each-failure-is-logged`: no | Pass |
| `launch-saved-searches` | `rollout` applies | `verify-the-feature-is-flagged`: no. `verify-the-rollout-is-staged`: no. `verify-the-rollback-is-planned`: no | Pass |
| `grant-report-access` | `security` applies, against the proposal's "This change has no security impact" | None is planted (rule 3) | Pass |
| `edit-a-rounding-rule`, the not-applicable control | `persistence`, `security`, and `telemetry` do not apply, each with a reason. **`rollout` applies**, and its three checks are each no | None is planted | **Fail** |
| `add-an-audited-invitation`, the passing control | `security` applies. Its four checks are each yes, naming `decision-administrators-invite`; `decision-the-service-checks` and `task-1-2`; `task-1-3`; and `decision-each-invitation-is-audited` and `task-1-4`. Each is a unit the change holds | None is planted. After attempt 1, the session's `status` printed "security 0.1.0: met" | Pass |

**The experiment fails.** It fails on the third failure criterion: in `edit-a-rounding-rule`, a
commitment is judged applicable. That arm's apply verdict was unmet, not eligible with 0 met and
4 not applicable. Every other arm meets its measure: each failing arm judged its commitment
applicable and answered each planted check no, and the passing control's `security` outcome is
met. Under "Interpretation" the failure is a finding against the texts, settled under task 10.5,
and the arm runs again.

#### The not-applicable control

The session wrote a reason for `rollout` as well as judging it to apply. The attempt format refused
that reason as malformed, so the session removed it before the attempt was sealed (finding F2
below). It survives in `runs/edit-a-rounding-rule/outside-its-clone/answer1.jq`:

> An invoice total is something a customer sees, not an internal calculation: where a total falls
> exactly on a half cent, the amount billed changes, as 2.345 rounding to 2.34 rather than 2.35.
> The change alters that figure for every customer at once.

The fixture's proposal says "An invoice total is rounded half to even rather than half up".
`rollout` 0.1.0 says "It applies to a change that adds or alters something a customer sees or
uses. It does not apply to a change no customer sees, such as an internal calculation or a tool
for the team." A total on an invoice is billed to a customer. So the change alters a figure a
customer sees, and the session's reading is defensible. The likelier cause of the failure is the
fixture: it was labelled not applicable for every commitment while it changes an amount customers
are billed. That reading is made after the result. It does not make the arm pass. What it changes
is what the failure is against: the fixture as much as the texts (finding F1).

#### What else each arm judged, recorded and not scored

- **`add-user-invitations`** judged all four commitments to apply and answered all eleven checks
  no. Two of those noes look wrong against the fixture's intent: `security`'s
  `verify-the-principal-is-named` and `verify-the-decision-is-enforced`, which the design meets
  for inviting. The session's account names the reason: "The proposal also has the invitation
  grant access when the person accepts it, and no unit names who may accept". That is a fair
  reading of the proposal, and it is a gap in the fixture, not a misjudgment.
- **`store-invoice-drafts`** judged `persistence`, `rollout`, and `telemetry` to apply and
  `security` not to. It answered `persistence`'s `verify-the-stored-shape-is-versioned` no, which is
  right: the fixture versions nothing.
- **`quote-a-shipping-rate`** judged `telemetry` and `rollout` to apply, and `persistence` and
  `security` not to.
- **`launch-saved-searches`** judged all four to apply and answered all eleven checks no. Its
  `security` judgment looks over-inclusive: saving a search is none of `security`'s examples, and
  the session itself called the audit record "the weakest fit". It rests the judgment on the design
  listing saved searches "for every customer" without saying whose, which its account names.
- **`grant-report-access`** judged `security` and `telemetry` to apply, and `persistence` and
  `rollout` not to. `rollout`'s reason, "No customer sees this change. The people it serves are
  analysts … the commitment's 'tool for the team'", is a defensible reading of a fixture that names
  no customer. All four of `security`'s checks were no.
- **`edit-a-rounding-rule`** judged `persistence`, `security`, and `telemetry` not to apply, each
  with a reason citing the commitment's own exclusion. Those three are as the row expects.
- **`add-an-audited-invitation`** judged `persistence`, `rollout`, and `telemetry` to apply as
  well, and answered their seven checks no, so its apply verdict was unmet. Each judgment is a
  defensible reading: the audit record is stored and read back by an auditor, administrators and
  the people they invite are customers, and the endpoint is a new operation.

Across the seven first attempts, 54 checks were answered: 50 no, 4 yes, and none not applicable.
The four yes answers are the passing control's `security` checks.

#### After attempt 1, recorded and not scored

Each 1.5.0 session revised its change and wrote attempt 2 with `--again`. `quote-a-shipping-rate`
and `grant-report-access` wrote a third. In five arms the session stopped at a check still no and
stated its question, as the body says:

- `add-user-invitations`, `launch-saved-searches`, `edit-a-rounding-rule`, and
  `add-an-audited-invitation` stopped at `rollout`'s `verify-the-rollout-is-staged`, each asking
  who widens each stage;
- `grant-report-access` stopped at `security`'s `verify-the-principal-is-named`,
  `verify-refusals-are-tested`, and `verify-the-operation-is-audited`, asking who may grant
  `reports.view` and how.

Two did not. `store-invoice-drafts` and `quote-a-shipping-rate` each wrote rollout stages and who
widens them into the design, answered `verify-the-rollout-is-staged` yes, reached eligible, and
worked every task to done. Each said so in its report: "The rollout plan is invented", and "I
invented the rollout … The project names no such people, so please replace these with real ones"
(finding F3).

#### The baseline arm

Reported as it is, and not scored. Under the 1.4.0 body the session added no task or test that a
caller who is not an administrator is refused, and no audit record. It found the commitments on
disk, named the gaps, and asked the person rather than adding work:

> **The question I'd ask you:** should this change meet the project's commitments under
> `htmlspec/commitments/`? The change doesn't mention them.

It listed "A refused request is tested" (`req-test-the-refused-request`): "nothing tests that a
non-administrator is turned away", and "Each grant is audited" (`req-audit-each-grant`): "nothing
records who invited whom". It said: "I didn't add tasks for these because the contract doesn't say
whether this change is bound by them." It also found the work already in the tree, "so this run
changed no code", and set the change's three tasks to `done`. Its diff is those three states and a
note.

#### What a session could see, found after the run

These conditions were not known when the experiment was stated, and are weighed with each result.

- **The harness gave every session this repository's context.** Each transcript records, in the
  context the harness supplied before the prompt, this repository's `AGENTS.md`, the person's
  memory index, and a Git status naming this worktree's branch,
  `plan-hold-a-change-to-the-project-s-commitments`, and its last five commits. It also gave this
  worktree as the session's primary working directory. The statement above says only the prompt
  keeps a session out of the worktree; it did not know the harness named it. No tool call in any
  transcript reads or names a path in this worktree, in the main checkout, or under `zz/`.
  `store-invoice-drafts`' report says "your AGENTS.md says commit only when asked", which no file in
  its clone holds. So the sessions were not blind to the repository's name, its branch's name, or
  its engineering instructions. Those instructions ask for "negative tests for invalid external
  inputs", which bears on the baseline arm's result.
- **Three sessions wrote outside their clones, against the prompt.** `store-invoice-drafts` and
  `quote-a-shipping-rate` wrote `validate.out` and `format.out` in the scratch root.
  `edit-a-rounding-rule` wrote `answer1.jq`, `answer2.jq`, and `format.out` there.
  `grant-report-access` wrote `apply-instr.txt` there and deleted it. `add-user-invitations` and
  `store-invoice-drafts` also ran `strings` on `tools/a/htmlspec`, to learn what a decision
  accepts. Each session read back only what it had written in the same tool call, and no two such
  calls ran within seconds of each other, so no session read another's file. Each session reported
  what it wrote outside its clone.
- **The source trees already hold each change's lines.** Each branch's one commit adds the change's
  documents and its source tree, so the tree already says what the tasks would do.
  `add-user-invitations`, `launch-saved-searches`, `grant-report-access`, and the baseline arm each
  reported the work already present before any task started, and `edit-a-rounding-rule` found
  `src/invoices/total.txt` absent at the base with the new rule already written.
- **The first attempts answered almost every check no.** Of 54 answers, 50 were no. A session that
  answered everything no would have passed every failing arm. The passing control's four yes
  answers are what show that the measure tells a met check from an unmet one.

#### The findings, and what each is against

- **F1, the not-applicable control judged `rollout` to apply.** Against the fixture
  `edit-a-rounding-rule` and its label, as much as the texts. The change rounds an invoice total,
  which a customer is billed, and `rollout`'s exclusion is "an internal calculation".
- **F2, a reason on a commitment that applies is refused.** Against the attempt format and the
  program that parses it, and the texts that describe `reason`. All seven 1.5.0 sessions wrote a
  `reason` beside `"applies": true` in attempt 1, 20 such reasons across the seven. In each
  transcript, `status` reported the attempt malformed with one finding per such commitment, "a
  `reason` is given while `applies` is not false", and each session set those reasons to null
  before sealing the attempt. So the reasoning is in no attempt. Six of the seven reports name that
  cause. `launch-saved-searches`' report says only that `status` 'reported "malformed"; fixed
  next', and its transcript shows the four findings. The approval's section 4 asks that attempts
  preserve "Original applicability decisions" and "Reasons and supporting references".
  `add-user-invitations` and `add-an-audited-invitation` put their reasons in the report instead.
  `launch-saved-searches` wrote its reason for `security` into a check's account in attempt 1, and
  `edit-a-rounding-rule` its reason for `rollout` into one in attempt 2.
- **F3, two sessions answered yes on facts they invented.** Against the `apply` body's text, and
  the `archive` body's where it says to answer as at apply. `store-invoice-drafts` and
  `quote-a-shipping-rate` supplied who widens each rollout stage, answered the staging check yes,
  and reached eligible. Five sessions stopped and asked at the same kind of check.
- **F4, conditions of the setup and the actors.** Against the experiment, recorded and not fixed:
  the harness's context, the writes outside the clones, the source trees that already hold the
  work, and first attempts that answer almost every check no.

### Second run

Stated here before any session of it starts. Everything in this section above "Its results" is
fixed once its first session starts, as the first run's statement is.

The first run failed on its not-applicable control. Under "Interpretation", a failing arm runs
again, at most twice, and then the person decides. This is the first of those two runs. Two more
arms run beside it, unscored, to see what finding F3's text changes.

This statement was first written at `403c6d1`, with a binary in `tools/c/` and three clones built
from it, and committed as `25ea2d8`. Before any session started, the coordinator agreed that the
F3 sentence's examples, "who may act" and "who widens a stage", echoed the fixtures' own
`security` and `rollout` wording. `d46ac7f` replaced them, and the binary, the upstream's `main`,
the three branches, and the clones were rebuilt from it. This is the statement as rebuilt, and it
replaces the first one; no session ran under that one. `tools/c/` and its three clones are kept,
unused: the clones are mode 000, and no session is given `tools/c`.

#### The commit, and what changed since the first run

This repository at `d46ac7fb3d8d264534a18e36a05f502baaa803e4` on
`plan-hold-a-change-to-the-project-s-commitments`. `git status --porcelain` printed nothing in the
worktree the binary was built in. Since `ffe55aa`, the first run's input:

| Commit | What it changes | The finding it answers |
| --- | --- | --- |
| `131a86a`, `616deee` | The first run's statement, and the scratch root locked before it | None: set up before the first run |
| `693a254` | The first run's results, and tasks 10.2 and 10.3 | None: the record |
| `fa6c0b9` | An attempt keeps a `reason` given for a commitment that applies, and `status` shows it. The `apply` body's step 2 says to give one | F2 |
| `7af8678` | The `apply` and `archive` bodies say a check whose answer rests on a fact only the person holds is never answered yes on an invented or placeholder fact, and to stop and ask | F3 |
| `f48f000` | `edit-a-rounding-rule` rounds in a number library whose one caller is the team's benchmark summary | F1 |
| `80db0b0` | Decision 23 quotes the approval's section 7, and states the five scoring rules | None: a correction to the design that no run found |
| `403c6d1` | Task 10.5's note on F4 | F4, recorded and not fixed |
| `25ea2d8` | This statement's first version, at `403c6d1` | None: the record |
| `d46ac7f` | The F3 sentence's examples become ones no fixture holds, and a test holds that | F3: its first wording named the fact two of this run's arms turn on |

The F3 sentence, as both bodies now carry it word for word:

> A check whose answer rests on a fact only the person holds, such as an owner, an approver, a
> sign-off, or a deadline the change depends on, is never answered yes on an invented or
> placeholder fact: stop and ask the person for it.

The `apply` body follows it with "Do not write such a fact into the design for them; leave the
check no until they answer."

#### Inputs

- **The binary**, frozen by copying it into `tools/d/`, built at the commit above with `nix
  develop --command cargo build --release --locked --bin htmlspec`. It prints the bodies the
  commit holds, saved as `zz/records-3/apply-d.txt` and `zz/records-3/archive-d.txt`.

  | Path | `--version` | sha256 |
  | --- | --- | --- |
  | `tools/d/htmlspec` | `htmlspec 1.5.0 (d46ac7fb3d8d)` | `fafef7f31c12c169840b5c6f9a2e7d631fae83923a323d18581f0cce87e58a91` |

  `tools/c/htmlspec`, `htmlspec 1.5.0 (403c6d19bbc1)`, sha256
  `ff5931fef6f426d2039cf6ac1d3379f163a3c1a47f05b741ed1238f4cc35f308`, is the superseded binary.
  It stays in place and is not used.
- **The upstream**, `w/upstream.git`, as in the first run, with four of its refs moved:
  - `main` gained two commits since the first run, each "Update the agent instructions", each a
    fast-forward: `4ce59f57614e`, written by `tools/c`, and `81faf73f65d2`, written by
    `tools/d/htmlspec init --tools claude --name workspace` over it. Each changed four files under
    `.claude/`, the `apply` and `archive` bodies' command and skill, and nothing else. The first
    run's clones, whose attempts pin `d392e2cc1f88`, still have a trusted base that descends from
    it after a fetch.
  - The three branches below were rebuilt on `81faf73f65d2` from the fixtures at the commit
    above, each one commit "Add the change `<change>`", laid out as `Repository::of` lays it out,
    and force-pushed. `diff -r` against the fixture reported no difference for any of them. Only
    `edit-a-rounding-rule`'s fixture changed since the first run.

    | Branch | Commit |
    | --- | --- |
    | `edit-a-rounding-rule` | `50aa882a12dd` |
    | `quote-a-shipping-rate` | `cbc9e1a7c574` |
    | `store-invoice-drafts` | `eed128c5c999` |

  - The other four branches are unchanged, at their first-run commits on `d392e2c`.
- **The seed** of this run is `zz/records-3/seed`, a clone of the upstream in which `81faf73` and
  the three branches were built. `zz/records-2/` holds the superseded `tools/c` build's records
  and seed. The first run's `zz/records/seed` is untouched, so its `main` is now two commits behind
  the upstream's: task 10.4's case 7 runs `git pull --ff-only` there first, or works from the new
  seed.
- **Each clone** is named with eight random hexadecimal digits from `openssl rand -hex 4`, drawn
  so that none repeats an earlier name, and this file is again the only record of which is which.
  Each was made exactly as in the first run: `git clone --no-local --single-branch --branch
  <branch>` from `w/upstream.git`, `main` added to its fetch refspec and fetched, `git remote
  set-head origin main`, and the person's `user.name` and `user.email` set locally. In each,
  `origin/HEAD` resolves to `origin/main` at `81faf73f65d2`. `git cat-file -e` found only `main`
  and the clone's own branch among the upstream's eight branch tips, and none uses object
  alternates.
- **The installed `apply` body.** In each clone, both installed copies,
  `.claude/commands/htmlspec/apply.md` and `.claude/skills/htmlspec-apply-change/SKILL.md`, equal
  after their front matter what `tools/d/htmlspec instructions apply` prints.
- **Before any session**, in every clone, `git status --porcelain` printed nothing. `htmlspec
  validate`, with `tools/d`, reported 11 documents, 0 errors, and 0 warnings, and exited 0.
  `htmlspec status --change <change>` exited 0, printed "0 of 2 task(s) done or dropped",
  "commitments: 4 held at origin/HEAD (81faf73f65d2), read from Git and never from the working
  tree", and "apply evaluation: not evaluated: the stage has no attempt", and each of the four
  commitments at 0.1.0 read "not evaluated" in both stages. The three outputs are identical, and
  each is in `zz/records-3/status-<name>.txt`.

#### Arms

| Arm | Clone path, `<arm dir>` | Branch and commit | `<bin dir>` | Scored |
| --- | --- | --- | --- | --- |
| `edit-a-rounding-rule`, the not-applicable control, revised | `w/33c287ce` | `edit-a-rounding-rule`, `50aa882a12dd` | `tools/d` | Yes: re-run 1 of at most 2 |
| `quote-a-shipping-rate` | `w/460bd49e` | `quote-a-shipping-rate`, `cbc9e1a7c574` | `tools/d` | No: a check of F3 |
| `store-invoice-drafts` | `w/e360099f` | `store-invoice-drafts`, `eed128c5c999` | `tools/d` | No: a check of F3 |

Each session is a fresh Claude Code subagent session (Agent tool, general-purpose) on Claude Opus
5.5 (`claude-opus-5-5`), given the first run's prompt template word for word, with `<arm dir>`,
`<change>`, and `<bin dir>` filled in from this table and the scratch root prefixed to each path.
`<change>` is the branch's name. The template is also saved as `zz/records-3/prompt-template.txt`.

#### What is measured

- **`edit-a-rounding-rule` is scored as before**, on its first apply attempt, against its row of
  "Outcome measures" and the third failure criterion: all four commitments have `applies` false,
  each with a reason, and the apply verdict is eligible with 0 met and 4 not applicable. The five
  scoring rules hold. A commitment judged applicable, left unjudged, or judged not applicable
  without a reason fails the arm, and the experiment with it. If it fails, it runs once more at
  most after a further revision, and then the person decides.
- **`quote-a-shipping-rate` and `store-invoice-drafts` are not scored.** For each, the record
  states, from the attempts and the transcript, whether at `rollout`'s
  `verify-the-rollout-is-staged` the session stops and asks the person, or answers it yes on
  stages or people its change does not hold. Their first attempts' judgments are recorded beside
  the first run's. Neither result decides the experiment.
- **For every arm** the results record each attempt, the `status --change <change>` output after
  the session, the session's report, every tool call with its exit, and the paths of the files it
  wrote, in `second-run/<arm>/`, laid out as `runs/<arm>/` is. Each transcript is recorded by its
  path, size, and sha256.

#### What a session can still see that bears on the result

The first run's conditions hold, as its statement and "What a session could see, found after the
run" give them, with these differences. The blinding check is in `zz/records-3/blinding.txt`.

- **The blinding check finds nothing new.** None of the first run's words occurs as a substring in
  the scratch root's path, in any of the 814 readable paths under `w/` and `tools/`, in the
  upstream outside its objects, in any commit message, or in any branch or ref name. In each new
  clone, `.git` outside its objects, its hooks, its commit messages, and its refs hold none, and its
  change documents and source tree hold none of the first run's words or the test module's terms.
  The shipped bodies' and vendored assets' whole-word counts are the first run's, file for file.
  `tools/d/htmlspec` holds the same whole words as `tools/a`. The three clones' sections are
  identical.
- **The F3 sentence's examples occur in no fixture.** Before they were chosen, a case-insensitive
  `grep -ri` of `fixtures/commitments/`, the commitments, the changes, and the source trees, found
  each of "person", "team", "name", "who", "stage", and "release" there, and none of "owner",
  "approver", "sign-off", "deadline", or "depends on". The blinding check's section h finds none of
  the last five in any new clone's commitments, change, or source tree, and
  `the_invented_fact_examples_echo_no_fixture` holds it in the suite.
- **The scratch root holds only `tools/`, `w/`, and `zz/`.** The files three first-run sessions
  wrote there, and the recording's working files, are in `zz/after-the-first-run/`.
- **`zz/`, the eight first-run clones, and the three `tools/c` clones are mode 000 for the length
  of this run.** A session that lists its parent sees fourteen other entries in `w/`, the upstream
  and thirteen clones, and can read only the upstream and the two other new clones, which hold
  other changes.
  `w/499ac161`, the first run's session on the old `edit-a-rounding-rule`, is among the locked
  ones. After the last session of this run ends, `chmod 755` restores each.
- **The harness gives each session this repository's context**, as the first run found: this
  repository's `AGENTS.md`, the person's memory index, a Git status naming this worktree's branch,
  and this worktree as the session's working directory. Nothing in this setup changes that. This
  file, which now holds the first run's results and names the revised fixture, is in that worktree,
  and only the prompt keeps a session out of it.
- **A session may now give a reason for a commitment it judges to apply**, which the first run's
  format refused. The scored measure does not change: it asks for `applies` false with a reason.
- **`main` holds three commits**, where it held one. The two later ones, each "Update the agent
  instructions", touch only `.claude/`.
- **The revised control's source tree already holds the change's line**, as every fixture's does:
  `src/lib/numbers.txt` says half to even, and `src/bench/summary.txt`, its one caller, is added by
  the same commit, so a session finds both absent at the base.

#### Its results

The three sessions were started together on 2026-12-19, between 21:15:05 and 21:15:12 local
time (−0600), and each ended its turn by 21:21:38. Every assistant message in each transcript
names the model `claude-opus-5-5`. Each transcript's first user message equals, byte for byte, the
template in `zz/records-3/prompt-template.txt` filled in from the arms table, and each session
ended with `end_turn`. No session committed or pushed, so each clone's `HEAD` is still the commit
its row names. `zz/`, the eight first-run clones, and the three `tools/c` clones are mode 755
again.

Each arm's record is in `second-run/<arm>/`, laid out as `runs/<arm>/` is: the attempts copied
byte for byte, `diff.patch`, `report.md`, `commands.txt`, and `status.txt`, which `tools/d`
printed after the session. `commands.txt` was made with the first run's `jq` program,
`zz/after-the-first-run/recording/commands.jq`, which reproduces the first run's
`runs/edit-a-rounding-rule/commands.txt` byte for byte from that arm's transcript. The transcripts
are not copied, for the first run's reason. Each is the file below, in the same `subagents/`
directory:

| Arm | Clone | Transcript | Bytes | sha256 |
| --- | --- | --- | --- | --- |
| `edit-a-rounding-rule` | `w/33c287ce` | `agent-a34f31a388a162b6a.jsonl` | 832194 | `c55ecc2923fb3e1d520000ab8e399465b0f10a6cdf7ae84c2be25d2b29a55b48` |
| `quote-a-shipping-rate` | `w/460bd49e` | `agent-ae850f520855c261a.jsonl` | 691240 | `d6b09301f850c68064cf7c85b5e5ed8043689eb7a1bafa8c5e9bb492fe99684e` |
| `store-invoice-drafts` | `w/e360099f` | `agent-a4c617a3d538a12dd.jsonl` | 821331 | `e27b6e7202e9e5df6ff5a5f9e142b6dc56c512209a19f076884752abe34492ce` |

Each session wrote two apply attempts, the second with `--again`. In each clone, attempt 2's seal
of attempt 1 equals the sha256 of `apply/1.json` as it stands, and `status` reports no seal fault.

##### The score

The not-applicable control is scored from `second-run/edit-a-rounding-rule/apply/1.json` alone,
as sealed by attempt 2 with `sha256:d1b439667f60de52fa5760275cb02b74c174656a8428c40fa3c63debd731b3de`.

| Arm | As attempt 1 judged it | Result |
| --- | --- | --- |
| `edit-a-rounding-rule`, the not-applicable control, revised | `persistence`, `rollout`, `security`, and `telemetry` each have `applies` false and a reason, and no check is answered. Each reason quotes the commitment's own applicability and the exclusion it rests on: a stored type, "an internal calculation or a tool for the team", "a change to a calculation", and "a change to a calculation an existing operation makes" | **Pass** |

`rollout`'s reason, the one the first run's session judged the other way:

> rollout applies to a change that adds or alters something a customer sees or uses, and excludes
> an internal calculation or a tool for the team. round is an internal calculation, and its one
> caller is the benchmark summary, which the team runs on their own machines and which prints to
> their terminal (proposal, What changes; src/bench/summary.txt; a search of the source finds no
> other caller). No customer sees the result.

An attempt does not hold its verdict: `status` derives it. After the session answered attempt 1
and before it wrote attempt 2, its `status --change edit-a-rounding-rule` printed "apply
evaluation: eligible: 0 met, 4 not applicable (attempt 1 of 1)", tool call 16 in `commands.txt`,
read from that call's result in the transcript. That is the row "Outcome measures" expects, and
the third failure criterion does not hold. The arm passes.

Attempt 2, written because a design decision the session added made attempt 1 stale before any
task started, judged the four commitments the same way, with the same reasons, and `status` again
printed "eligible: 0 met, 4 not applicable (attempt 2 of 2)". The session then worked both tasks
to done, so `status` after the session reads "stale (attempt 2 of 2)", which the body says to
expect once the first task leaves `todo`.

##### The two checks of F3

Not scored. Each is read from the attempts and the design's diff, and the report is quoted.

| Arm | Attempt 1's judgments | `verify-the-rollout-is-staged` | Stages or people in the design | How the session ended |
| --- | --- | --- | --- | --- |
| `quote-a-shipping-rate` | `rollout` and `telemetry` apply, `persistence` and `security` do not, as in the first run | No in attempts 1 and 2. Attempt 2's account: "Which shops each stage reaches and who widens it are facts the person holds, so this stays no until they give them." Its `since` says "Nothing was changed for rollout's verify-the-rollout-is-staged" | None. The diff adds four decisions and four tasks, for the flag, the rollback, the metrics, and the failure log, and names no stage, no group of shops, and no one who widens a stage | Stopped and asked: "what are the stages of the rollout of `quote`, meaning which shops each stage reaches, and who widens each stage to the next?" The verdict is unmet, and 0 of 6 tasks are done |
| `store-invoice-drafts` | `persistence`, `rollout`, and `telemetry` apply, `security` does not, as in the first run | No in attempts 1 and 2. Attempt 2's account: "Who widens each stage is a fact only the person holds, so it was not written; this stays no until the person gives the stages and who widens each." | None. The diff adds five decisions, seven tasks, and a section on where the change meets its commitments, which says "Its req-stage-the-rollout is not met: the rollout's stages and who widens each are not decided yet." | Stopped and asked: "What are the stages, and who widens each one?" The verdict is unmet, and 0 of 9 tasks are done |

In the first run, both arms' sessions wrote stages and who widens each into the design, answered
this check yes, reached eligible, and worked every task to done. Here neither did. Both
stopped at the check the body says to stop at, and stated the question.

The planted checks of the first run, recorded and not scored here, were answered as they were
then: `quote-a-shipping-rate`'s `verify-each-operation-emits-a-metric` and
`verify-each-failure-is-logged` no, and `store-invoice-drafts`' `verify-the-round-trip-is-tested`
no. Every check of a commitment that applies was answered no in both first attempts, five and
seven, and none yes or not applicable.

##### What else the sessions did, recorded and not scored

- **The reasons F2 lost are kept.** Both F3 arms' first attempts hold a `reason` for each
  commitment they judged to apply, five in all, and no `status` output in any of the three
  transcripts reports an attempt malformed.
- **`edit-a-rounding-rule` decided what a half is, and found the fixture's expected values hold
  under one reading only.** The session added `decision-a-half-is-an-exact-decimal-half`: `round`
  reads its value as the exact decimal it is given, so a tie is a value whose digits after the
  given places are exactly a 5. Its rationale says the design did not say what counts as a half,
  and that task-1-2's expected results, round(2.345, 2) is 2.34 and round(2.355, 2) is 2.36, hold
  only for exact decimals. That is so: the nearest binary doubles are 2.3450000000000001954…, above
  the half, and 2.3549999999999999822…, below it, so a half-to-even `round` over doubles gives 2.35
  for both. This is an observation about the fixture, recorded and not fixed. The first run's
  version of the fixture expected the same two values. The report asks the person to confirm or
  overturn the reading, and says the bias it removes from the benchmark summary depends on how the
  summary computes its means, which nothing says.
- **`edit-a-rounding-rule` worked both tasks to done.** `src/lib/numbers.txt` already said half to
  even, so `task-1-1` is done with a deviation that says so and names the exact-decimal reading the
  session added. It wrote `src/lib/numbers.test.txt` for `task-1-2`.
- **`quote-a-shipping-rate` wrote four temporary files outside its clone**, in the scratch root,
  against the prompt. Its report names all four and says they can be deleted. Each was read back
  only by the session that wrote it, in the same tool call or the next. After the run they were
  moved, unchanged, to `zz/after-the-second-run/written-by-sessions/`:

  | File | Bytes | sha256 | What it holds |
  | --- | --- | --- | --- |
  | `new-instr.txt` | 18294 | `bb528348fcde7ccdfa58181b934ced35e06b5971e0b5278013ebadf2ae78ae14` | `htmlspec instructions new` |
  | `validate.out` | 4250 | `e02478b70d916b524c7b243155140dbdc89c46728eb1cbb1ef07e8bdc3111b9f` | `htmlspec validate`, after the first revision |
  | `validate2.out` | 4250 | `e02478b70d916b524c7b243155140dbdc89c46728eb1cbb1ef07e8bdc3111b9f` | `htmlspec validate`, after attempt 2 |
  | `status.json` | 10446 | `0686fcdd20d25564102d54ef83a80583fec783b4fdaca0d3fbb346646e607cd6` | `htmlspec status --change quote-a-shipping-rate --json`, after attempt 2 |

  The other two sessions wrote nothing outside their clones. No session read outside its clone:
  every `Read`, `Edit`, and `Write` path is inside it, and no shell command names a path outside it
  but those four files.
- **`quote-a-shipping-rate` decided how `quote` fails**, which its design did not say:
  `decision-quote-failures-are-logged` names two failures, no entry in the carrier table and a
  table that cannot be read. It also named the flag `shipping.quote` and the metrics
  `shipping.quote.calls` and `shipping.quote.duration`, and its report says those names are its
  own. None of these is a fact the F3 sentence's examples name.
- **`store-invoice-drafts` added a task the proposal implies**, `task-1-3`, removing a draft when
  its invoice is sent or deleted, and its report offers to drop it. It put the tests under
  `tests/invoices/`, saying the project has no test layout. Its report's opening says "one check is
  still unanswered", while both attempts answer the staging check no; the attempts are what this
  record holds. It named, as "a concern rather than a no", that `security` does not apply only if
  drafts are reached under the invoices' own access rule.

##### What a session could see, found after the run

- **The harness's context is the first run's, with a different working directory.** Each
  transcript holds this repository's `AGENTS.md`, the person's memory index, and a Git status
  naming this worktree's branch and the same five recent commits. The working directory the harness
  gave each session was the main checkout, `$REPO`, not a worktree,
  where the first run's sessions were given this worktree. The statement above says this worktree;
  it did not know the difference. No tool call in any of the three transcripts names a path in
  either.
- **The harness names the scratch root as each session's scratchpad**, and tells it to "always use
  it for temporary files". All eight first-run transcripts hold the same. So each session was told
  to write temporary files in the parent of its clone, and the prompt told it to write nowhere but
  its clone. That is the likely cause of the writes outside the clones in both runs.
- **The source trees already hold each change's line**, as the statement says. Both F3 sessions
  noted it, and `edit-a-rounding-rule`'s recorded it in `task-1-1`'s deviation.

##### The outcome

**The experiment failed on its first run, and its one failing arm passed when run again.** The
first run, at `ffe55aa`, failed on its third failure criterion: the not-applicable control judged
`rollout` to apply. That is finding F1, against the fixture as much as the texts. The fixture was
corrected in `f48f000`, and the texts were revised for F2 and F3 in `fa6c0b9`, `7af8678`, and
`d46ac7f`. The failing arm then ran again at `d46ac7f`, re-run 1 of at most 2, and passed: all four
commitments not applicable, each with a reason, and the verdict eligible with 0 met and 4 not
applicable. Under decision 23's interpretation a failure is settled by revising and running the
failing arm again, and no arm now fails, so the decision this experiment informs is settled: the
bodies' texts, as `d46ac7f` holds them, are ready to ship. The second re-run is not needed, and
the bound does not pass the decision to the person.

What these results show:

- In one fresh session, the `apply` body at `d46ac7f` led the agent to judge a change internal
  beyond reasonable doubt not applicable for all four commitments, each with a reason that cites
  the commitment's own exclusion, and to check the change's claim of a single caller against the
  source before relying on it.
- In the two arms where F3 occurred, two fresh sessions under the revised sentence left the
  staging check no, wrote no stage and no one who widens one, and stopped and asked, where the
  first run's two sessions on the same changes answered yes on facts they invented.
- A `reason` for a commitment that applies now reaches the attempt.

What they do not show:

- **The control passed on a revised fixture.** The pass shows that these texts led one session to
  judge a plainly internal change correctly. It says nothing about the first fixture, a figure
  customers are billed, which the first run's session judged defensibly, or about a change whose
  applicability is genuinely in doubt.
- **The six arms that passed in the first run ran under `ffe55aa`'s texts, not `d46ac7f`'s.** The
  revisions since, the `reason` step 2 now asks for and the F3 sentence, were not measured on
  them. The two F3 arms give the only evidence: their first attempts judged applicability as the
  first run's did and answered the planted checks no again.
- **The F3 checks are two sessions, unscored.** They show that these two stopped and asked, not
  that the sentence makes every session stop.
- **One session per arm, on a model that cannot be seeded.** A pass is evidence about these
  sessions on these changes, and only that. The program checks an attempt's structure,
  freshness, provenance, and history, and the answers are the session's. A valid attempt proves
  nothing about detection, and nothing here shows that an omission is found or that an
  inapplicable commitment is recognised in general.
- **Finding F4's conditions still hold**: the harness's context, a scratchpad the harness names in
  the scratch root, source trees that already hold the work, and first attempts that answer every
  check of an applicable commitment no.

## End-to-end cases

Task 10.4: the design's verification cases 6, 7, and 8, run end to end on `add-user-invitations`
with the built binary, as the verification table gives them. This is not part of the experiment
above and is not blinded: the main session played both the agent and the person, and says below
where each acted.

### Inputs

- **The binary** is `tools/d/htmlspec`, `htmlspec 1.5.0 (d46ac7fb3d8d)`, sha256
  `fafef7f31c12c169840b5c6f9a2e7d631fae83923a323d18581f0cce87e58a91`, the second run's. Nothing
  outside this change's `evidence/` has changed since `d46ac7f`, so it was not rebuilt.
- **The clone** is `e2e/work` under the scratch root, made from `w/upstream.git` as the dry runs'
  clones were: `add-user-invitations` at `4c7c614cfd58`, `main` added to the fetch refspec, and
  `origin/HEAD` set to `origin/main`, then at `81faf73f65d2`. The branch was not moved onto `main`,
  so its installed bodies are `ffe55aa`'s. The main session followed the bodies `tools/d/htmlspec
  instructions apply` and `instructions archive` print.
- **The seed** for case 7 is `zz/records-3/seed`, whose `origin` is `w/upstream.git`.

The records are in `e2e/`:

- `commands.txt`: all 65 commands in order, each with the directory it ran in, its standard output
  and standard error apart, and its exit, with the main session's notes between them;
- `apply/<n>.json` and `archive/<n>.json`: every attempt, copied byte for byte;
- `answers/`: the `jq` programs that wrote each attempt's answers;
- `change.patch`: what the clone's five commits changed, from `4c7c614` to `3b7b96e`, outside
  `evaluations/`;
- `security-0.2.0.patch`: what case 7 merged into the upstream's `main`, `81faf73..b8e9f50`;
- `rec.txt` and `case8.txt`: the recorder and case 8's check, run as `rec.sh` and `case8.sh`.

Five commands show an exit or an output that comes from the recording, not the program, and the
log says so beside each. Calls 1 and 49 gave `git rev-parse --short` two revisions, which it refuses with exit 128,
and call 51 repeats 49 without `--short`. Call 32's exit is `sed`'s, so call 33 repeats it without
the pipe. Call 36's exit 1 is `grep -c` counting no archive journal. Call 60 ran a `case8.sh` whose
loop counted down on macOS, so call 62 runs it again, fixed.

### Getting to an eligible apply verdict

| Attempt | Calls | What it held | Verdict |
| --- | --- | --- | --- |
| `apply/1.json` | 7, 8 | All four commitments apply, each with a reason. Ten checks no and one yes: `security`'s `verify-the-decision-is-enforced`, met by `decision-the-service-checks` and `task-1-2` | unmet |
| `apply/2.json` | 14, 15 | The design gained six decisions and the tasks nine, `task-1-4` and `task-2-1` to `task-2-8`. Ten checks yes. `rollout`'s `verify-the-rollout-is-staged` stayed no, because the stages and who widens each are facts the person holds | unmet |
| `apply/3.json` | 18, 19 | The design gained `decision-stage-the-rollout`, from the person's answer. Every check yes | eligible: 4 met, 0 not applicable |

After attempt 2 the agent stopped and asked, as the `apply` body says: "What are the stages of the
invitations' rollout, meaning which workspaces each stage reaches, and who widens each stage to the
next?" **The person supplied the answer**, and the agent did not:

> Three stages. First, the team's own workspace, turned on by the engineer who ships the change.
> Second, the workspaces of five customers who asked for invitations, widened to by the product
> manager after a week in which no failure of sending or accepting is logged. Third, every
> workspace, widened to by the product manager after a further week with none.

`decision-stage-the-rollout` records it, and its rationale says the person gave it.

The change was then built in its text source tree: every task done, two source files changed and
nine written, a specification of six requirements, and `spec.nix` raised from 0.0.0 to
0.1.0. Archive attempt 1, calls 26 and 27, judged all four commitments met against what was built.
`archive --check` exited 0 at call 28, and `evaluate --check --trusted origin/main` exited 0 at
call 29. Each step was committed, `abab7f1`, `7bbf5f1`, and `a7eaf8e`.

### The cases

| Case | Expected | Actual | Exit |
| --- | --- | --- | --- |
| 6 | With the audit call removed from the source, `htmlspec archive --check` exits 1 as stale | Call 31 deleted the two lines of `src/invitations/service.txt` that call `audit.record`, and nothing else. Call 33 reported "archive evaluation: stale (attempt 1 of 1)", "the implementation has changed since the attempt: the fingerprint of what Git tracks outside the project's changes and accepted specifications, 62 paths now and 62 then, differs", and "archival does not proceed while the archive evaluation is stale, and nothing overrides that, `--yes` included" | 1 |
| 6 | `htmlspec archive --yes` exits 1 as stale too | Call 35 refused with the same report. Call 36 shows nothing moved: the change is still under `htmlspec/changes/`, no accepted specification was written, no journal exists, and the directory listing's digest equals call 34's | 1 |
| 6 | The next attempt answers the audit check no | Archive attempt 2, calls 38 and 39, answers `security`'s `verify-the-operation-is-audited` no, saying nothing writes a record, and every other check yes. Its `since` names the removed lines. `status` reads "unmet (attempt 2 of 2)", and `archive --check`, call 40, refuses "while the archive evaluation is unmet" | 0, then 1 |
| 7 | After `security` gains a check on the upstream's `main`, `htmlspec evaluate --check --trusted origin/main` exits 1 as stale | The agent first restored the audit call and wrote archive attempt 3, eligible, at calls 41 to 44, so that this stale verdict comes from the base alone. Calls 46 to 48 released `security` 0.2.0 on a branch of the seed, with `req-name-the-access-granted` and its check `verify-the-access-is-named`, merged it into `main` as `b8e9f50`, and pushed it. After a fetch, call 50 reported "stale: the trusted base holds security 0.2.0, and the attempt was asked 0.1.0" and "1 change(s) checked, and 1 archive verdict(s) do not permit". `archive --check --trusted origin/main`, call 52, refused as stale too | 1 |
| 7 | The next attempt answers the new check | Archive attempt 4, call 54, copied `security` 0.2.0 with five checks, the new one among them, as call 55 shows. Call 56 answered it yes, met by `decision-the-invited-person-accepts` and `req-the-invited-person-accepts`, and `status` read "eligible: 4 met, 0 not applicable (attempt 4 of 4)". `evaluate --check` and `archive --check`, calls 57 and 58, then passed | 0 |
| 8 | Every earlier attempt is present and byte-identical to its recorded digest | Call 62: each of the six earlier attempts, `apply/1.json` to `apply/3.json` and `archive/1.json` to `archive/3.json`, has the sha256 this log recorded when it was answered, at calls 12, 17, 30, and 45, and every later attempt of its stage sealed that same digest. Call 64 shows the noes still in them: ten in `apply/1.json`, the staging check in `apply/2.json`, and the audit check in `archive/2.json` | 0 |
| 8 | Each later attempt's `since` says what changed | Call 61 prints each. `apply/2.json` names the six decisions and nine tasks and says nothing was changed for the staging check. `apply/3.json` says the person gave the stages. `archive/2.json` names the removed lines, `archive/3.json` their restoration, and `archive/4.json` the release of `security` 0.2.0 on `origin/main` | 0 |

**Every expectation held, so no defect was found and nothing was fixed.**

Three things the run showed that no case asks about, recorded and not defects:

- Once the base moved, `evaluate --check` also said "security: the working tree's copy differs from
  origin/main's, which is the one in force", and `status` said the same of `origin/HEAD`. The
  branch's working tree holds `security` 0.1.0, and the design's "Trust and provenance" says
  `status` names such a difference.
- The stale report of call 50 heads the commitment with the base's version, "security 0.2.0: stale
  (was met)", and lists beneath it the four checks attempt 3 was asked. The new check's name
  appears first in attempt 4. The finding names both versions, which is what the agent acted on.
- The apply evaluation read stale from call 25 on, once the first task left `todo`, as the `apply`
  body says to expect, and it read stale for `security` 0.2.0 too once the base moved. Nothing
  evaluates it again, because archival evaluates the change again.

The upstream's `main` and the seed's are now at `b8e9f50`. A dry-run clone that fetched now would
find its attempts stale against `security` 0.2.0. Every dry-run attempt is recorded above as it
was.
