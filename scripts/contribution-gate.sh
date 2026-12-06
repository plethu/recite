#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage:
  contribution-gate.sh review         Review every open pull request
  contribution-gate.sh review PR...   Review the named pull requests
  contribution-gate.sh sweep          Close pull requests left without an issue
  contribution-gate.sh decide         Read decision input JSON on stdin (tests)
  contribution-gate.sh links          Read {title, body} JSON on stdin, print the issues checked

Applies CONTRIBUTING's issue-first rule to pull requests from people outside
.github/maintainers.txt: one explanatory comment, a label, and closure after
STALE_DAYS (default 14) only when no issue is linked. Never reads or runs pull
request files. Requires GH_TOKEN with pull-requests and issues write access.
EOF
}

script_dir="$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(dirname -- "$script_dir")"
gate_dir="$script_dir/contribution-gate"
repository="${GITHUB_REPOSITORY:-plethu/recite}"
stale_days="${STALE_DAYS:-14}"
marker='<!-- recite-contribution-gate -->'
needs_issue_label='contribution/needs-issue'
awaiting_label='contribution/awaiting-maintainer'
contributing="https://github.com/${repository}/blob/main/CONTRIBUTING.md"
new_issue="https://github.com/${repository}/issues/new/choose"

allowlist_json() {
  grep -Ev '^[[:space:]]*(#|$)' "$repo_root/.github/maintainers.txt" | jq -Rn '[inputs | gsub("^\\s+|\\s+$"; "")]'
}

# The comment speaks for the maintainer; keep it short and actionable.
message_for() {
  local state="$1" issue="$2" title="$3"
  local title_hint=''
  # The title is the contributor's text, so the comment never quotes it.
  if [[ -n "$issue" && ! "$title" =~ ^\[REC-[1-9][0-9]*\]\  ]]; then
    title_hint=$'\n\n'"The squash commit takes this pull request's title, so it needs the form \`[REC-${issue}] <type>: <subject>\`. I can adjust it when merging if you'd rather."
  fi
  case "$state" in
    needs-issue)
      cat <<EOF
Thanks for this! Recite reviews pull requests against an issue, so we can agree on the change before anyone spends time on code review.

Please [open an issue](${new_issue}), or find an existing one, and add \`Closes #N\` to this pull request's description. Once I've marked the issue \`contribution/welcome\`, this pull request is in my review queue.

A pull request without a linked issue closes after ${stale_days} days; you're welcome to open it again once the issue is ready. [CONTRIBUTING.md](${contributing}) has the details.
EOF
      ;;
    awaiting-maintainer)
      cat <<EOF
Thanks! This links #${issue}, which I haven't marked as open for contributions yet. I'll look at the issue first; you don't need to do anything meanwhile, and this stays open while you wait.${title_hint}
EOF
      ;;
    assigned-elsewhere)
      cat <<EOF
Thanks! #${issue} is assigned to someone else, so I'll check with them before reviewing this; nothing for you to do meanwhile.${title_hint}
EOF
      ;;
    welcome | accepted)
      cat <<EOF
Thanks! This is in my review queue.${title_hint}
EOF
      ;;
  esac
}

decide() {
  jq -c -f "$gate_dir/decide.jq"
}

links() {
  jq -c -f "$gate_dir/links.jq"
}

api() {
  gh api -H 'X-GitHub-Api-Version: 2022-11-28' "$@"
}

set_label() {
  local pr="$1" label="$2" wanted="$3" present="$4"
  if [[ "$wanted" == 1 && "$present" == 0 ]]; then
    api --method POST "repos/${repository}/issues/${pr}/labels" -f "labels[]=${label}" >/dev/null
  elif [[ "$wanted" == 0 && "$present" == 1 ]]; then
    api --method DELETE "repos/${repository}/issues/${pr}/labels/${label//\//%2F}" >/dev/null
  fi
}

upsert_comment() {
  local pr="$1" state="$2" body="$3"
  local existing comment_id old_body
  existing="$(api --paginate "repos/${repository}/issues/${pr}/comments" \
    --jq ".[] | select(.user.login == \"github-actions[bot]\" and (.body | startswith(\"${marker}\"))) | {id, body}" | tail -n 1)" || return 1
  # A first comment is posted only when something is needed from the author
  # or they are waiting on the maintainer; later states update it in place.
  if [[ -z "$existing" ]]; then
    [[ "$state" == welcome || "$state" == accepted || -z "$body" ]] && return 0
    api --method POST "repos/${repository}/issues/${pr}/comments" -f "body=${marker}"$'\n'"${body}" >/dev/null || return 1
    return 0
  fi
  comment_id="$(jq -r .id <<<"$existing")"
  old_body="$(jq -r .body <<<"$existing")"
  [[ -z "$body" || "$old_body" == "${marker}"$'\n'"${body}" ]] && return 0
  api --method PATCH "repos/${repository}/issues/comments/${comment_id}" -f "body=${marker}"$'\n'"${body}" >/dev/null
}

review_one() {
  local pr="$1" pr_json author labels body title linked issues_json number issue_json decision state issue
  pr_json="$(api "repos/${repository}/pulls/${pr}")" || return 1
  [[ "$(jq -r .state <<<"$pr_json")" == open ]] || return 0
  author="$(jq -r .user.login <<<"$pr_json")" || return 1
  labels="$(jq -c '[.labels[].name]' <<<"$pr_json")" || return 1
  body="$(jq -r '.body // ""' <<<"$pr_json")" || return 1
  title="$(jq -r .title <<<"$pr_json")" || return 1
  linked="$(jq -n -c --arg title "$title" --arg body "$body" '{title: $title, body: $body}' | links)" || return 1
  issues_json='[]'
  for number in $(jq -r '.[]' <<<"$linked"); do
    if ! issue_json="$(api "repos/${repository}/issues/${number}" 2>&1)"; then
      # A number that names no issue, or a deleted one, simply isn't linkage; anything else is a failure.
      grep -qE 'HTTP (404|410)' <<<"$issue_json" && continue
      printf '%s\n' "$issue_json" >&2
      return 1
    fi
    issues_json="$(jq -c --argjson issue "$issue_json" '. + [$issue | {number, is_pull_request: has("pull_request"), state, labels: [.labels[].name], assignees: [.assignees[].login]}]' <<<"$issues_json")" || return 1
  done
  decision="$(jq -n -c --argjson allowlist "$(allowlist_json)" --arg author "$author" \
    --argjson labels "$labels" --arg body "$body" --argjson issues "$issues_json" \
    '{allowlist: $allowlist, pr: {author: $author, labels: $labels, body: $body}, issues: $issues}' | decide)" || return 1
  state="$(jq -r .state <<<"$decision")" || return 1
  issue="$(jq -r '.issue // ""' <<<"$decision")" || return 1
  case "$state" in
    exempt | accepted | welcome | assigned-elsewhere | awaiting-maintainer | needs-issue) ;;
    *)
      echo "unexpected gate decision for #${pr}: ${decision}" >&2
      return 1
      ;;
  esac
  echo "#${pr} by ${author}: ${state}${issue:+ (#${issue})}"
  [[ "$state" == exempt ]] && return 0

  local has_needs has_awaiting want_needs=0 want_awaiting=0
  has_needs="$(jq -r --arg l "$needs_issue_label" 'if any(.[]; . == $l) then 1 else 0 end' <<<"$labels")" || return 1
  has_awaiting="$(jq -r --arg l "$awaiting_label" 'if any(.[]; . == $l) then 1 else 0 end' <<<"$labels")" || return 1
  case "$state" in
    needs-issue) want_needs=1 ;;
    awaiting-maintainer | assigned-elsewhere) want_awaiting=1 ;;
  esac
  set_label "$pr" "$needs_issue_label" "$want_needs" "$has_needs" || return 1
  set_label "$pr" "$awaiting_label" "$want_awaiting" "$has_awaiting" || return 1
  upsert_comment "$pr" "$state" "$(message_for "$state" "$issue" "$title")" || return 1
}

review() {
  local prs=("$@")
  if ((${#prs[@]} == 0)); then
    mapfile -t prs < <(api --paginate "repos/${repository}/pulls?state=open&per_page=100" --jq '.[].number')
  fi
  local pr failures=0
  for pr in "${prs[@]}"; do
    [[ "$pr" =~ ^[1-9][0-9]*$ ]] || {
      echo "invalid pull request number: $pr" >&2
      return 2
    }
    review_one "$pr" || {
      echo "review failed for #${pr}" >&2
      failures=$((failures + 1))
    }
  done
  ((failures == 0))
}

sweep() {
  local pr labelled_at age_days
  local now
  now="$(date -u +%s)"
  while read -r pr; do
    [[ -n "$pr" ]] || continue
    labelled_at="$(api --paginate "repos/${repository}/issues/${pr}/events" \
      --jq ".[] | select(.event == \"labeled\" and .label.name == \"${needs_issue_label}\") | .created_at" | tail -n 1)"
    [[ -n "$labelled_at" ]] || continue
    age_days=$(((now - $(date -u -d "$labelled_at" +%s)) / 86400))
    if ((age_days >= stale_days)); then
      echo "#${pr}: no linked issue after ${age_days} days, closing"
      api --method POST "repos/${repository}/issues/${pr}/comments" \
        -f "body=Closing, since there's still no linked issue after ${stale_days} days. Thanks for the interest; once an issue is marked \`contribution/welcome\`, a new pull request that links it is very welcome." >/dev/null
      api --method PATCH "repos/${repository}/pulls/${pr}" -f state=closed >/dev/null
    fi
  done < <(api --paginate "repos/${repository}/issues?state=open&labels=${needs_issue_label//\//%2F}&per_page=100" \
    --jq '.[] | select(has("pull_request")) | .number')
}

case "${1:-}" in
  review)
    shift
    review "$@"
    ;;
  sweep) sweep ;;
  decide) decide ;;
  links) links ;;
  -h | --help | help) usage ;;
  *)
    usage >&2
    exit 2
    ;;
esac
