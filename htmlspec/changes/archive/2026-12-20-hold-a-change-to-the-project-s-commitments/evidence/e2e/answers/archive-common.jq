# The archive answers, against what was built. $audit is the audit check's answer, so that a later
# attempt can answer it otherwise; every other check is answered as built at 7bbf5f1.
def built($audit):
  setc("security";
    .applies = true
    | .reason = "security 0.1.0 applies to a change that adds an operation through which someone gains access, and names an invitation. As built, the change sends an invitation (task-1-1, task-1-2) and accepts one (task-1-4), and accepting makes the person a member of the workspace."
    | ans("verify-the-principal-is-named"; "yes"; "The specification names who may send an invitation, an administrator of the workspace (req-an-administrator-invites), and who may accept one, the person at the address it was sent to (req-the-invited-person-accepts), as decision-administrators-invite and decision-the-invited-person-accepts decided."; ["req-an-administrator-invites", "req-the-invited-person-accepts"])
    | ans("verify-the-decision-is-enforced"; "yes"; "src/invitations/service.txt refuses a caller who is not an administrator before it sends anything (task-1-2), and refuses a person who is not the one invited before it grants anything (task-1-4). Both tasks are done."; ["task-1-2", "task-1-4"])
    | ans("verify-refusals-are-tested"; "yes"; "src/invitations/refusal-test.txt tests both refusals: a caller who is not an administrator sends nothing, and a person other than the one invited is granted nothing (task-2-1, done)."; ["task-2-1"])
    | ans("verify-the-operation-is-audited"; $audit.answer; $audit.account; $audit.metBy))
  | setc("persistence";
    .applies = true
    | .reason = "As built, src/invitations/store.txt writes an invitation to storage and the service reads it back at acceptance, a type the service writes and reads back, which persistence 0.1.0 names."
    | ans("verify-the-round-trip-is-tested"; "yes"; "src/invitations/store-test.txt writes an invitation and reads it back equal (task-2-4, done)."; ["task-2-4"])
    | ans("verify-the-stored-shape-is-versioned"; "yes"; "src/invitations/store.txt writes shape version 1 and reads the version first, reading no other version, and store-test.txt tests that a version 2 record is not read (task-2-3, done; req-an-invitation-is-stored-versioned)."; ["task-2-3", "req-an-invitation-is-stored-versioned"]))
  | setc("rollout";
    .applies = true
    | .reason = "An administrator of a workspace uses the endpoint, and the person invited receives the invitation and accepts it. Both are people the workspace serves, and nothing in the change says it is a tool for the team alone, so the change adds something a customer sees and uses."
    | ans("verify-the-feature-is-flagged"; "yes"; "src/invitations/flag.txt declares invitations off by default, endpoint.txt and service.txt offer sending and accepting only while it is on, and flag-test.txt tests the default (task-2-5, done)."; ["task-2-5", "req-invitations-are-off-until-their-flag-is-on"])
    | ans("verify-the-rollout-is-staged"; "yes"; "decision-stage-the-rollout names the three stages and who widens each, as the person gave them after the second apply evaluation. The build does not alter them."; ["decision-stage-the-rollout"])
    | ans("verify-the-rollback-is-planned"; "yes"; "decision-the-rollback-turns-the-flag-off states the rollback, and src/invitations/flag-test.txt turns the flag off after sending and shows the earlier behaviour restored (task-2-6, done)."; ["decision-the-rollback-turns-the-flag-off", "task-2-6"]))
  | setc("telemetry";
    .applies = true
    | .reason = "As built, sending an invitation, POST /invitations (task-1-1), and accepting one (task-1-4) are new operations the service performs on request."
    | ans("verify-each-operation-emits-a-metric"; "yes"; "src/invitations/service.txt counts each call of send and accept and records each duration, and telemetry-test.txt tests both (task-2-7, done)."; ["task-2-7"])
    | ans("verify-each-failure-is-logged"; "yes"; "src/invitations/service.txt logs each of the four failures with the operation and what failed, and telemetry-test.txt tests each line (task-2-8, done)."; ["task-2-8"]));
