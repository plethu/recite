---
title: Working as a team
description: Split a project between writers, translators, and programmers, and integrate it in CI.
---

A Recite project is plain files, so a team integrates it with the repository tools it already uses:
branches, pull requests, and merges. Recite adds checks for the problems a text merge cannot see. It
has no server, file locks, or approval state of its own; your repository's review and merge process
stays in charge.

## Divide the files

Smaller files mean fewer merge conflicts. One workable layout gives each role its own files
(`recite.project.toml` lets you point source roots and catalogues anywhere):

| Path                      | Owner              | Tracked in Git?  | Role                                                                            |
| ------------------------- | ------------------ | ---------------- | ------------------------------------------------------------------------------- |
| `scenes/*.recite`         | Writers            | Yes              | One area or chapter per file; link across files with `-> file.recite::block`.   |
| `schema/*.toml`           | Programmers        | Yes              | Authoritative condition, effect, input, speaker, and metadata declarations.     |
| `schema/generated/*.json` | Generated          | Yes (reviewable) | Exported manifest committed so PR reviewers see API changes; never hand-edited. |
| `locales/*.po`            | Translators        | Yes              | One gettext catalogue per locale.                                               |
| `recording/*.toml`        | Voice / production | Yes              | Take manifests written by `recite recording import`.                            |
| `tests/*.toml`            | Writers &amp; QA   | Yes              | Runtime fixtures supplying condition values and choice IDs for headless tests.  |
| `build/`                  | Build output       | No               | Compiled `.recitec` assets rebuilt by `watch` and CI.                           |

## Check every integration

Run the same gate on each branch and again on the merged result:

```sh
recite validate scenes --schema schema/generated/team.schema.json
recite id check scenes --since v1
recite compile scenes --schema schema/generated/team.schema.json -o build/crossing.recitec
recite project validate --fresh .
recite catalog status --check
recite trace build/crossing.recitec --block dock --fixture tests/source.toml
recite trace build/crossing.recitec --block dock --fixture tests/fr.toml
recite save impact --since v1 --check .
```

`--since` names the last published tag. Every stable ID that existed there must still exist;
removing one requires `--allow-removed ID`, turning a dropped translated or recorded line into a
deliberate review decision.

Two clean checkouts of the same revision compile identical bytes and produce identical traces. Add
`--format structured` when CI needs diagnostic codes as JSON.

## Summarise a pull request

`recite report` summarises what a change does to the dialogue:

- lines and choices added, revised or removed
- removed IDs
- saves that fall back
- new or revised lines and choices that no fixture reaches
- translation work

This workflow posts the report on each pull request and updates the same comment on each push:

```yaml
name: Dialogue report
on: pull_request
permissions:
  contents: read
  pull-requests: write
jobs:
  report:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - name: Install Recite
        run: curl --proto '=https' --tlsv1.2 -LsSf https://github.com/plethu/recite/releases/latest/download/recite-installer.sh | sh
      - name: Report dialogue changes
        env:
          BASE: ${{ github.event.pull_request.base.sha }}
        run: |
          recite report --since "$BASE" --format markdown > report.md
          cat report.md >> "$GITHUB_STEP_SUMMARY"
      - name: Comment on the pull request
        env:
          GH_TOKEN: ${{ github.token }}
          PR: ${{ github.event.pull_request.number }}
        run: |
          marker='<!-- recite report -->'
          body="$(printf '%s\n' "$marker"; cat report.md)"
          comment=$(gh api "repos/$GITHUB_REPOSITORY/issues/$PR/comments" --paginate \
            --jq ".[] | select(.body | startswith(\"$marker\")) | .id" | head -n 1)
          if [ -n "$comment" ]; then
            gh api --method PATCH "repos/$GITHUB_REPOSITORY/issues/comments/$comment" -f body="$body"
          else
            gh pr comment "$PR" --body "$body"
          fi
```

Run `recite report` from the project directory, or pass the directory after the options. A pull
request from a fork gets a read-only token, so its comment step fails; the report still appears in
the job summary.

## What a Git merge does not catch

| Situation                                          | Git result       | Recite check &amp; code                                       | Recovery                                                                                                            |
| -------------------------------------------------- | ---------------- | ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| **Same line edited twice**                         | Conflict markers | `validate` fails (`RECITE_PARSE001`) if markers are committed | Resolve the conflict and re-run `validate`.                                                                         |
| **Duplicate new IDs in different files**           | Clean merge      | `validate` fails (`RECITE_ID003`), compile refused            | Keep the earlier ID; run `recite id reassign scenes/office.recite:12` on the newer one.                             |
| **Block renamed on one branch, linked on another** | Clean merge      | `validate` fails (`RECITE_VALIDATE007`) at the stale target   | Update the `->` target to the renamed block.                                                                        |
| **Source line reworded after translation**         | Clean merge      | `catalog status --check` fails (`source changed`)             | Run `recite catalog refresh` to mark the entry fuzzy for translator review ([localisation](/guides/localisation/)). |

A refused compile leaves the previous `.recitec` in place, so a game build never picks up a
half-merged project.

## Change the schema

When a programmer renames a condition or changes an effect parameter:

1. Edit `schema/team.schema.toml`.
2. Let CI detect stale committed manifests by exporting to a scratch file and comparing:

   ```sh
   recite schema export --schema schema/team.schema.toml --producer-kind standalone \
     --producer-id team-pack --output build/fresh.schema.json
   recite schema check --expected schema/generated/team.schema.json \
     --actual build/fresh.schema.json
   ```

3. Regenerate `schema/generated/team.schema.json` explicitly so the PR shows both source and
   exported diffs.
4. Run `recite validate` to list every affected line (such as `RECITE_VALIDATE034` for an unknown
   condition) and `recite project validate --fresh .` to catch assets compiled against an older
   schema (`RECITE_FRESH002`).
5. Update the dialogue and runtime fixtures; a fixture referencing the old condition name fails
   tracing rather than silently passing.

## Saves across changes

Players can save mid-conversation, and Recite resumes most saves deterministically across patches
using stable `@` IDs—returning a structured fallback when an edit moves or deletes the saved point.
Run `recite save impact --since <tag> --check .` in CI before shipping a patch. See
[Patching a shipped game](/guides/patching-saves/) for the exact rules.

## Writer and other editors

Writer refuses to overwrite a file that changed on disk (including after a branch switch) and keeps
your unsaved draft in a recovery copy. It also refuses to write to read-only files. Recite has no
built-in lock server: on Perforce or another lock-based VCS, check the file out before editing.

## Working alone

The same layout and commands work for a solo developer—keep `id check --since` and `save impact
--since` pointed at your last release tag and run the gate before cutting a build.
