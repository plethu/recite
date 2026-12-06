# Decides where an open pull request stands against the issue-first rule.
#
# Input:  {allowlist: [login], pr: {author, labels: [name], body},
#          issues: [{number, is_pull_request, state, labels: [name], assignees: [login]}]}
#         where `issues` holds the issues the body links, in body order.
# Output: {state, issue}, with state one of
#   exempt               a maintainer or allowlisted bot
#   accepted             the maintainer applied contribution/accepted to the PR
#   welcome              linked to an open issue marked contribution/welcome
#   assigned-elsewhere   that issue is assigned to someone other than the author
#   awaiting-maintainer  linked to an issue the maintainer hasn't marked yet
#   needs-issue          no linked issue

def includes($x): any(.[]; . == $x);
def has_label($name): .labels | includes($name);
def open_to($author): (.assignees | length) == 0 or (.assignees | includes($author));

.pr.author as $author
| [.issues[] | select(.is_pull_request | not)] as $issues
| [$issues[] | select(.state == "open" and has_label("contribution/welcome"))] as $welcome
| if .allowlist | includes($author) then {state: "exempt", issue: null}
  elif .pr | has_label("contribution/accepted") then {state: "accepted", issue: null}
  elif $welcome | any(open_to($author)) then
    {state: "welcome", issue: ($welcome | map(select(open_to($author))) | first | .number)}
  elif ($welcome | length) > 0 then {state: "assigned-elsewhere", issue: ($welcome | first | .number)}
  elif ($issues | length) > 0 then {state: "awaiting-maintainer", issue: ($issues | first | .number)}
  else {state: "needs-issue", issue: null}
  end
