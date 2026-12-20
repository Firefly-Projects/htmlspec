# Helpers for answering an attempt. setc(name; f) edits one commitment; ans(id; answer; account;
# metBy) answers one check of the commitment it is applied to.
def setc($name; f): .commitments |= map(if .name == $name then f else . end);
def ans($id; $a; $acct; $met): .checks |= map(if .id == $id then .answer = $a | .account = $acct | .metBy = $met else . end);
