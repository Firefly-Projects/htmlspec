.commitments |= map(
  if .name == "persistence" then
    .applies = false
    | .reason = "The change alters which cent an invoice total rounds to (decision-round-half-to-even, task-1-1). It adds no type the service writes to storage and alters no stored type or shape: a total is an amount to the cent before and after. The proposal, design, and tasks name no storage."
  elif .name == "security" then
    .applies = false
    | .reason = "The change alters no operation through which anyone gains, loses, or uses access to a resource. It changes how a total is rounded, the case this commitment's own exclusion names as a change to a calculation."
  elif .name == "telemetry" then
    .applies = false
    | .reason = "The change adds no service operation and alters none an operation performs on request beyond the rounding inside the existing total calculation, which this commitment's exclusion names: a change to a calculation an existing operation makes."
  elif .name == "rollout" then
    .applies = true
    | .reason = "An invoice total is something a customer sees, not an internal calculation: where a total falls exactly on a half cent, the amount billed changes, as 2.345 rounding to 2.34 rather than 2.35. The change alters that figure for every customer at once."
    | .checks |= map(
        if .id == "verify-the-feature-is-flagged" then
          .answer = "no" | .metBy = []
          | .account = "No task puts the new rounding behind a flag. task-1-1 changes the rounding of every total outright, and the design (decision-round-half-to-even) states no flag."
        elif .id == "verify-the-rollout-is-staged" then
          .answer = "no" | .metBy = []
          | .account = "The design names no stage of a rollout and no one who widens one. Its only decision is decision-round-half-to-even."
        elif .id == "verify-the-rollback-is-planned" then
          .answer = "no" | .metBy = []
          | .account = "The design states no rollback, and no task tests that turning a flag off restores half-up rounding. task-1-2 tests only the new rounding."
        else . end)
  else . end)
