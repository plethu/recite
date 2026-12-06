# Lists the issues a pull request links, in the order the gate checks them: the
# title's [REC-N] issue, which the Git policy also checks, then the first few
# issues the body links with the policy's keywords. HTML comments are template
# guidance, not linkage. The cap bounds the API calls one pull request can cause.
def body_links:
  gsub("(?s)<!--.*?-->"; "")
  | [scan("(?i)(?:^|[^A-Za-z0-9])(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?|refs|references)[ \t]+#([1-9][0-9]*)(?![A-Za-z0-9_])")
     | .[0] | tonumber];

([.title | scan("^\\[REC-([1-9][0-9]*)\\] ") | .[0] | tonumber] + (.body | body_links))
| reduce .[] as $n ([]; if any(.[]; . == $n) then . else . + [$n] end)
| .[0:4]
