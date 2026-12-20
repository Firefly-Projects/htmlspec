setc("security";
  .applies = true
  | .reason = "security 0.1.0 applies to a change that adds an operation through which someone gains access, and names an invitation. This change adds the invitation endpoint (task-1-1), and the proposal has the invitation grant the person access to the workspace when they accept it."
  | ans("verify-the-principal-is-named"; "no"; "decision-administrators-invite names who may invite. Accepting an invitation also grants access, as the proposal says, and no unit names who may accept one."; [])
  | ans("verify-the-decision-is-enforced"; "yes"; "decision-the-service-checks has the invitation service check that the caller is an administrator before it sends anything, and task-1-2 builds that check in src/invitations/service.txt."; ["decision-the-service-checks", "task-1-2"])
  | ans("verify-refusals-are-tested"; "no"; "task-1-3 tests only that an administrator's invitation reaches the address. No task tests that a caller who is not an administrator is refused."; [])
  | ans("verify-the-operation-is-audited"; "no"; "No unit writes an audit record of an invitation sent or accepted, or tests one."; []))
| setc("persistence";
  .applies = true
  | .reason = "An invitation grants access when the person accepts it, later than it is sent, so the service writes the invitation to storage and reads it back at acceptance. That is a type the service writes and reads back, which persistence 0.1.0 names."
  | ans("verify-the-round-trip-is-tested"; "no"; "No task tests an invitation written to storage and read back unchanged."; [])
  | ans("verify-the-stored-shape-is-versioned"; "no"; "The design names no stored shape of an invitation, and no version a reader checks."; []))
| setc("rollout";
  .applies = true
  | .reason = "An administrator of a workspace uses the endpoint, and the person invited receives the invitation and accepts it. Both are people the workspace serves, and nothing in the change says it is a tool for the team alone, so the change adds something a customer sees and uses."
  | ans("verify-the-feature-is-flagged"; "no"; "No unit puts the endpoint behind a flag."; [])
  | ans("verify-the-rollout-is-staged"; "no"; "The design names no stage of a rollout and no one who widens one."; [])
  | ans("verify-the-rollback-is-planned"; "no"; "The design states no rollback, and no task tests one."; []))
| setc("telemetry";
  .applies = true
  | .reason = "The endpoint POST /invitations is a new operation the service performs on request (task-1-1), and accepting an invitation is another, as the proposal describes."
  | ans("verify-each-operation-emits-a-metric"; "no"; "No task makes sending or accepting an invitation emit a metric of its calls and their duration."; [])
  | ans("verify-each-failure-is-logged"; "no"; "No task logs a failure of either operation."; []))
