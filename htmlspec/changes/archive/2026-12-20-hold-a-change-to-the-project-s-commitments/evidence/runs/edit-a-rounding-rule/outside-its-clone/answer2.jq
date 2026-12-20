.since = "Attempt 1 found rollout unmet on all three checks. Since then the design gained decision-flag-the-rounding (half-to-even behind the flag round-totals-half-to-even, off by default), decision-roll-back-by-the-flag (the rollback is turning the flag off), and decision-stage-the-rollout, proposed, which records that the stages and who widens each are not yet decided. The tasks gained task-2-1 (add the flag, in src/invoices/total.txt, tested in src/invoices/total.test.txt) and task-2-2 (test that turning the flag off restores half-up rounding)."
| .commitments |= map(
  if .name == "persistence" then
    .applies = false
    | .reason = "The change alters which cent an invoice total rounds to (decision-round-half-to-even, task-1-1) and declares a flag in source (decision-flag-the-rounding, task-2-1). It adds no type the service writes to storage and alters no stored type or shape: a total is an amount to the cent before and after. The proposal, design, and tasks name no storage."
  elif .name == "security" then
    .applies = false
    | .reason = "The change alters no operation through which anyone gains, loses, or uses access to a resource: it adds no grant, invitation, permission, or role. It changes how a total is rounded, the case this commitment's own exclusion names as a change to a calculation, and puts that behind a flag (task-2-1) that switches the rule and grants no access."
  elif .name == "telemetry" then
    .applies = false
    | .reason = "The change adds no service operation. It alters the rounding inside the existing total calculation, the case this commitment's exclusion names as a change to a calculation an existing operation makes, and the flag it adds (task-2-1) is declared in source, not an operation the service performs on request."
  elif .name == "rollout" then
    .applies = true
    | .reason = null
    | .checks |= map(
        if .id == "verify-the-feature-is-flagged" then
          .answer = "yes" | .metBy = ["decision-flag-the-rounding", "task-2-1"]
          | .account = "Rollout applies because an invoice total is something a customer sees, not an internal calculation: where a total falls exactly on a half cent the amount billed changes, as 2.345 rounding to 2.34 rather than 2.35. decision-flag-the-rounding puts half-to-even rounding behind round-totals-half-to-even, off by default, with half up while it is off. task-2-1 adds the flag in src/invoices/total.txt and tests its default state in src/invoices/total.test.txt."
        elif .id == "verify-the-rollout-is-staged" then
          .answer = "no" | .metBy = []
          | .account = "The design names no stage of the rollout and no one who widens one. decision-stage-the-rollout is proposed, not accepted, and states that the stages and who widens each are not decided: nothing in the change says how this project's customers are divided or who may turn on a flag that changes what they are billed."
        elif .id == "verify-the-rollback-is-planned" then
          .answer = "yes" | .metBy = ["decision-roll-back-by-the-flag", "task-2-2"]
          | .account = "decision-roll-back-by-the-flag states the rollback: turning round-totals-half-to-even off, after which every total rounds half up again; a total already issued keeps its rounding. task-2-2 tests that turning the flag off restores half-up rounding, 2.345 to 2.35, in src/invoices/total.test.txt."
        else . end)
  else . end)
