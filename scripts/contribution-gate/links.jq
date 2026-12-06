# Lists the issue numbers a pull-request body links with the keywords the Git
# policy accepts, in order and without repeats. HTML comments are template
# guidance, not linkage.
gsub("(?s)<!--.*?-->"; "")
| [scan("(?i)(?:^|[^A-Za-z0-9])(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?|refs|references)[ \t]+#([1-9][0-9]*)(?![A-Za-z0-9_])")
   | .[0] | tonumber]
| reduce .[] as $n ([]; if any(.[]; . == $n) then . else . + [$n] end)
