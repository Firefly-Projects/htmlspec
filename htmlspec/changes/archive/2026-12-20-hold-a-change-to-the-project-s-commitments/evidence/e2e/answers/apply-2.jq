.since = "Attempt 1 left ten checks no. The design gained decision-the-invited-person-accepts, decision-each-grant-is-audited, decision-an-invitation-is-stored, decision-invitations-are-measured, decision-invitations-ship-behind-a-flag, and decision-the-rollback-turns-the-flag-off, and the tasks gained task-1-4 and task-2-1 to task-2-8, each naming its files and its test. Nothing was changed for rollout's verify-the-rollout-is-staged: the stages and who widens each are facts the person holds, and none has been given."
| setc("security";
  .applies = true
  | .reason = "security 0.1.0 applies to a change that adds an operation through which someone gains access, and names an invitation. This change adds sending an invitation (task-1-1) and accepting one (task-1-4), and accepting grants the person access to the workspace."
  | ans("verify-the-principal-is-named"; "yes"; "decision-administrators-invite names who may send an invitation, an administrator of the workspace, and decision-the-invited-person-accepts names who may accept one, the person at the address it was sent to."; ["decision-administrators-invite", "decision-the-invited-person-accepts"])
  | ans("verify-the-decision-is-enforced"; "yes"; "The invitation service checks the caller before it sends anything (decision-the-service-checks, task-1-2), and checks the person accepting before it grants anything (decision-the-invited-person-accepts, task-1-4), both in src/invitations/service.txt."; ["decision-the-service-checks", "task-1-2", "decision-the-invited-person-accepts", "task-1-4"])
  | ans("verify-refusals-are-tested"; "yes"; "task-2-1 tests, for each operation that alters access, that a caller who may not act is refused: a caller who is not an administrator sends nothing, and a person other than the one invited is granted nothing."; ["task-2-1"])
  | ans("verify-the-operation-is-audited"; "yes"; "decision-each-grant-is-audited has the service call the audit record writer when an invitation is sent and when one is accepted, and task-2-2 adds the call and tests that each record names who acted and what changed."; ["decision-each-grant-is-audited", "task-2-2"]))
| setc("persistence";
  .applies = true
  | .reason = "decision-an-invitation-is-stored has the service store an invitation until it is accepted and read it back at acceptance. That is a type the service writes to storage and reads back, which persistence 0.1.0 names."
  | ans("verify-the-round-trip-is-tested"; "yes"; "task-2-4 writes an invitation, reads it back, and shows the value read equal to the value written."; ["task-2-4"])
  | ans("verify-the-stored-shape-is-versioned"; "yes"; "decision-an-invitation-is-stored gives the stored shape version 1, and task-2-3 makes the reader check it before it reads the rest."; ["decision-an-invitation-is-stored", "task-2-3"]))
| setc("rollout";
  .applies = true
  | .reason = "An administrator of a workspace uses the endpoint, and the person invited receives the invitation and accepts it. Both are people the workspace serves, and nothing in the change says it is a tool for the team alone, so the change adds something a customer sees and uses."
  | ans("verify-the-feature-is-flagged"; "yes"; "decision-invitations-ship-behind-a-flag puts sending and accepting behind the flag invitations, off by default, and task-2-5 adds it and tests its default."; ["decision-invitations-ship-behind-a-flag", "task-2-5"])
  | ans("verify-the-rollout-is-staged"; "no"; "The design still names no stage of the rollout and no one who widens one. Which workspaces each stage reaches and who widens it are facts the person holds, so this stays no until they give them."; [])
  | ans("verify-the-rollback-is-planned"; "yes"; "decision-the-rollback-turns-the-flag-off states the rollback, and task-2-6 tests that turning the flag off restores the earlier behaviour."; ["decision-the-rollback-turns-the-flag-off", "task-2-6"]))
| setc("telemetry";
  .applies = true
  | .reason = "Sending an invitation, POST /invitations (task-1-1), and accepting one (task-1-4) are new operations the service performs on request."
  | ans("verify-each-operation-emits-a-metric"; "yes"; "decision-invitations-are-measured has sending and accepting each count their calls and record their duration, and task-2-7 adds the metrics and tests them."; ["decision-invitations-are-measured", "task-2-7"])
  | ans("verify-each-failure-is-logged"; "yes"; "decision-invitations-are-measured names the four failures of the two operations, and task-2-8 logs each with the operation and what failed, and tests each line."; ["decision-invitations-are-measured", "task-2-8"]))
