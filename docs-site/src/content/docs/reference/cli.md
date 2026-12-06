---
title: CLI
description: Reference for the shipped recite CLI commands.
---

The `recite` binary is the headless surface of the toolchain: everything a CI job, a writer, or an
engine build step needs without an editor or adapter. This page covers common commands; `recite
--help` owns the full command and flag list.

Path arguments accept one or more `.recite` files or directories containing them. `PROJECT_ROOT` is
any folder in a project; Recite finds `recite.project.toml` there or above. Validation-style
commands report structured diagnostics with stable codes; runtime and filesystem failures exit
non-zero with a CLI error message.

## Command map

Top-level commands act on dialogue source or compiled assets in the build pipeline. A noun group
names a thing other than the dialogue itself, so work on it sits under one name. Every command is
one word; variants are options:

| Group              | Commands                                                                                                           |
| ------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `id`               | `check`, `assign`, `rename`, `reassign`                                                                            |
| `prose`            | `check`                                                                                                            |
| `catalog`          | `status`, `refresh`                                                                                                |
| `recording`        | `status`, `export`, `import`                                                                                       |
| `schema`           | `inspect`, `export`, `check`                                                                                       |
| `project`          | `validate`                                                                                                         |
| `save`             | `impact`, `inspect`                                                                                                |
| Top-level commands | `new`, `validate`, `compile`, `extract`, `watch`, `run`, `trace`, `coverage`, `play`, `bench`, `import`, `explain` |

`recite <group>` lists its commands, and `recite <group> <command> --help` documents one.

Inside a project, commands read `recite.project.toml`, from the folder you run them in or any folder
above. Without paths, `validate`, `compile`, `extract`, `id check`, `id assign` and `prose check`
read the project's sources (leaving out `[discovery].excludes`), and `validate`, `compile` and
`extract` use its `[project].schema`. `project validate`, `watch`, `bench`, `schema check`,
`catalog`, `recording` and `play` default to the project here. `run`, `trace`, `coverage` and `play`
default to the block of the scene that uses the asset. Cross-file targets such as
`src/objects.recite::objects` resolve from the project root whichever path you pass, so `recite
validate .`, `recite validate src` and `recite validate src/arrival.recite` agree. Explicit
arguments always win.

## Starting a project

### `recite new [PATH]`

Creates a project in `PATH`, or the current folder: `recite.project.toml` with one scene, a
`src/main.recite` scene that plays straight away, a runtime fixture in `tests/` that answers its
choice, and a `.gitignore` for `build/`. It refuses before writing anything if any of those files
already exists. [First Scene](/getting-started/first-scene/) walks through the result.

## Authoring checks

### `recite validate [--schema <SCHEMA>] [--only <CATEGORY>] [PATHS]...`

Validates dialogue source without writing compiled output: syntax, structure, and references.

With `--schema`, it also checks metadata, markup and declarations against a schema manifest. `--only
markup` or `--only metadata` reports just that diagnostic category; syntax errors are always
reported because they stop validation. `--only metadata` needs a schema, passed or declared.

### `recite prose check [PATHS]...`

Checks spelling and grammar in line and choice prose with the settings in the nearest
`recite.project.toml` `[prose]` table, and never flags headers, IDs, conditions or other syntax.
Findings are warnings with `RECITE_PROSE` codes; the command exits 1 when it reports any, while
`validate` and `compile` ignore prose. See [checking spelling and grammar](/guides/prose-checking/).

### `recite id check [--since <REF>] [--allow-removed <ID>]... [PATHS]...`

Reports stable line and choice ID diagnostics: missing, malformed, or duplicate IDs.

With `--since`, it also fails for every ID that existed under the same paths at that git revision
but is now gone, because translations and saves keyed on a shipped ID no longer match. Use your last
release tag, and pass `--allow-removed <ID>` for each line you removed on purpose. Moving a line to
another file keeps its ID. If the revision is not available, for example in a shallow CI clone
without tags, the command fails instead of comparing against nothing.

### `recite id assign [--dry-run | --check] [PATHS]...`

Appends a generated stable ID to every line and choice header that has none, after the header's last
field. Existing IDs are never rewritten. If a file has syntax errors or a malformed ID, it reports
those diagnostics and leaves every file unchanged.

`--dry-run` lists each planned ID (`path:line  @id  header`) and writes nothing; a later run
generates new IDs. `--check` writes nothing and fails while any line or choice lacks an ID, for CI.

### `recite id rename <ID|PATH:LINE> <NEW_ID> [PATHS]... [--catalog <PATH>]...`

Renames one stable ID and every catalogue context keyed on it, in one edit. Select the header by its
current ID, or by `PATH:LINE` when the ID is duplicated. The new ID may be written with or without
its `@`.

Without `PATHS`, the command uses the sources of the nearest `recite.project.toml`. Catalogues come
from that manifest's `[discovery].catalogs` globs, such as `catalogs = ["locales/*.po"]`, plus any
`--catalog` paths. In each catalogue, `msgctxt` values equal to the old ID or `old_id&variant` are
rewritten, including obsolete `#~` entries and previous `#|` values, keeping the variant suffix.

The command refuses a malformed ID, one containing `&`, `:` or `/`, one already used by a line or
choice, and one that still keys catalogue entries. Refused or failed renames leave every file
unchanged. Renaming changes identity: after a release, `recite id check --since <TAG>` reports the
old ID as removed until you acknowledge it with `--allow-removed`.

### `recite id reassign <ID|PATH:LINE> [PATHS]... [--catalog <PATH>]...`

Gives one header a freshly generated stable ID, with the same refusals and catalogue updates as `id
rename`. Use it to repair a duplicate ID that two branches added: select the copy to change with
`PATH:LINE`. When the old ID is duplicated, only that header changes, and the catalogue entries stay
with the other header.

## Schema

### `recite schema inspect <SCHEMA>`

Projects a standalone schema TOML or generated schema manifest JSON to a versioned, deterministic
JSON summary on stdout. The input extension selects the authoritative loader: `.toml` uses
standalone source loading and `.json` uses the generated-manifest loader. Generated manifests are
read-only; this command does not invoke producers or write files. The JSON retains typed ownership,
freshness and provenance; machine paths use an explicit encoding rather than lossy text conversion.

### `recite schema export --schema <SCHEMA> --output <OUTPUT>`

Engine authoring tools can add paired `--producer-kind <KIND> --producer-id <STABLE-ID>` flags. The
canonical export then records the engine resource as its producer, with a fingerprint derived from
that identity and validated schema content. The default export preserves the standalone source
producer.

Exports standalone schema TOML or a generated manifest JSON as validated, canonical manifest JSON.
Engine schema producers can use the public `recite_core::schema::export_schema_manifest_json`
function for typed Rust declarations and the same canonical serializer. The command rejects an
output path that aliases its input and replaces the output only after validation. `--format
structured` reports versioned command records with diagnostics or artifact metadata for authoring
tools; their `command` field is `schema export`.

### `recite schema check [PROJECT_ROOT]` or `--expected <EXPECTED> --actual <ACTUAL>`

Reports whether a schema still matches what its producer exports. Given a project (the working
directory by default), it compares the manifest's `[project].schema` with a fresh export from the
producer registered in `recite.producer.toml`. Running that producer is the command's explicit
purpose; its output is staged, compared and removed, and the project's schema is never written.
Given `--expected` and `--actual`, it compares those two exports instead, as CI does when it keeps
both files.

## Building

### `recite compile --output <OUTPUT> [--schema <SCHEMA>] [PATHS]...`

Compiles source dialogue into a deterministic MessagePack `.recitec` asset. Identical validated
input produces identical bytes when compile options, including the output asset ID/path, are the
same.

### `recite project validate [--fresh] [PROJECT_ROOT]`

Validates `recite.project.toml` and the compiled assets it references. `--fresh` checks only whether
those assets are fresh relative to current source fingerprints, schema fingerprint, and compiler
compatibility version. Wire it into CI to catch stale assets.

### `recite watch [--baseline <REF|ASSET>] [PROJECT_ROOT]`

Watches project inputs and rebuilds manifest assets on change. This is the authoring loop companion
to editor diagnostics. With `--baseline`, or `[saves] baseline` in `recite.project.toml`, each
successful rebuild also prints the `save impact` report against a git revision or compiled asset.
That report is readable output only.

## Saves

[Patching a shipped game](/guides/patching-saves/) explains how saves resume after a patch.

### `recite save impact [OPTIONS] [CANDIDATE]`

Options: `--baseline <ASSET>` or `--since <REF>`, `--check`, `--allow-fallback <BLOCK>`, and
`--format text|json`.

Saves a session at every point a player could save in the baseline and restores each one against the
candidate, using the runtime's own restore. The candidate is a compiled asset or a project root
(default `.`), built in memory. `--baseline` names a compiled asset; `--since` builds the project as
it was at a git revision, such as the last release tag. Without either, a project candidate uses its
`[saves] baseline`. Assets are paired by asset ID. The report counts save points that restore
exactly, in unchanged blocks, with edited text, relocated, or fall back, and lists each fallback
with its source location and reason. `--check` fails while a fallback is outside the blocks named by
`--allow-fallback`. `--format json` lists every save point.

### `recite save inspect [--asset <ASSET>] [--format text|json] <SAVE>`

Decodes a saved session without the game: its asset, block, position, waiting prompt or blocking
effect, and deferred effects. With `--asset`, it also reports how the save restores against that
compiled asset. The output names stable IDs and effect functions, not line text.

## Localisation

### `recite extract [--output <OUTPUT>] [--schema <SCHEMA>] [PATHS]...`

Extracts gettext POT entries. Each entry's `msgctxt` is the stable ID, and comments carry file,
block and speaker context for translators.

### `recite catalog status [PROJECT_ROOT] [--catalog <PATH>]... [--check] [--format text|json]`

Compares each project catalogue with the current source, as a refresh would leave it. It lists every
entry that is missing, untranslated, needs review, or whose source changed since it was translated,
with its source location, and says whether the catalogue needs a refresh. Nothing is written.
`--check` exits 1 when anything needs attention, and `--format json` gives a deterministic report
for CI tools. Catalogues come from `[discovery].catalogs` plus any `--catalog`.

### `recite catalog refresh [PROJECT_ROOT] [--catalog <PATH>]...`

Updates each catalogue from the current source, as Writer's refresh does: new entries are added
untranslated, removed entries become obsolete, and a translation whose source changed is kept but
marked fuzzy with the previous source recorded. It never marks anything reviewed. One catalogue that
cannot be refreshed stops the command before any file is written.

### `recite recording status [PROJECT_ROOT] [--locale <LOCALE>] [--check] [--format text|json]`

Reports which lines need recording in the source language, or in one locale whose catalogue declares
it. Each line is to record, recorded, approved, unvoiced, stale (its text, speaker or direction
changed after recording), not ready (no reviewed translation yet) or obsolete. `--check` fails when
anything is to record, stale or obsolete; `--format json` adds counts per block and per speaker.

### `recite recording export [PROJECT_ROOT] [OPTIONS]`

Options: `--locale <LOCALE>`, `--block <BLOCK>`, `--state <STATE>`, `--handoff <NAME>`, `--format
csv|json` and `--output <PATH>`; `--block` and `--state` repeat. Lists the lines a handoff would
contain, by default those to record or stale, and writes the script only to `--output`. Each row
carries the line's ID, block, location, speaker, direction, source and recording text, and revision,
with empty `take`, `by`, `date` and `note` columns for the studio.

### `recite recording import <FILE> [PROJECT_ROOT] [OPTIONS]`

Options: `--locale <LOCALE>`, `--format csv|json` and `--apply`. Validates a returned script and
reports every refused row: unknown lines, the wrong locale, repeated takes, lines changed since the
handoff, untranslated lines and takes that are not in the project. Only with `--apply`, and only
when nothing is refused, does it record the takes in `recording/<locale>.toml` (or
`recording/source.toml`). Importing the same file again adds nothing.

## Running

### `recite run [--block <BLOCK>] --fixture <FIXTURE> <ASSET>`

Runs a compiled asset headlessly. The TOML fixture supplies condition results, prompt answers, and
effect acknowledgement policy. The output reads as a script: each line under its speaker, every
choice of a prompt with the fixture's pick marked `>`, and effects, conditions, the ending and
collected deferred effects labelled in the same column. Stable IDs and results sit on the right. On
a terminal the words wrap under their column; piped output keeps one entry per line. A missing
fixture entry fails with the exact key the prompt expects.

### `recite trace [--metrics] [--block <BLOCK>] --fixture <FIXTURE> <ASSET>`

Emits the same headless run as deterministic JSON, the default format for snapshot tests,
conformance checks, and CI. `--metrics` adds instrumentation, including timing fields that are not
snapshot-stable.

### `recite coverage [OPTIONS] [--fixture <FIXTURE>]... <ASSET>`

Runs each fixture from the start block and reports which blocks were entered, which lines were
delivered, which choices were offered or selected, and which `:if`, `:else` and `:match` arms were
taken. Anything no run reached is listed as not reached by these fixtures; coverage never claims
that content is unreachable. A run that is missing an answer, fails, or reaches `--max-steps`
(10,000 runtime operations by default) still reports what it reached, and the report is then
partial.

Without `--fixture`, coverage runs the fixtures that the project's `[discovery].fixtures` globs
select, such as `fixtures = ["tests/fixtures/*.toml"]` in `recite.project.toml`.

Arms have no stable ID, so they are named after their branching statement, as in
`src/gate.recite:15:1#else`, and the name moves when the source above them changes. `--format json`
prints a `coverage/1` document with fingerprints of the asset, schema, fixtures and their
catalogues, so a saved report can be recognised as stale.

`--require coverage.toml` fails the command when any listed unit is not visited, naming the fixtures
that reached its block. A required choice must be selected, not only offered:

```toml
blocks = ["yard"]
lines = ["slipped"]
choices = ["unlock"]
arms = ["src/gate.recite:15:1#else"]
```

### `recite play [OPTIONS] [--scene <SCENE>] [--block <BLOCK>] [PATH]`

Interactive playback for writers. `PATH` is a project folder or a compiled `.recitec` asset, and
defaults to the project here. A project is built in memory, so nothing is written, and play starts
at the block of its first scene or the one `--scene` names; `--block` overrides either. `--ui
auto|tui|plain` selects the surface, `--keymap standard|vim` the TUI bindings, and `--locale` plus
repeatable `--catalog LOCALE=PATH` preview translations through the runtime locale provider.

`--ui auto` uses the TUI only when stdin and stdout are interactive terminals; otherwise it falls
back to `--ui plain`. Use `--ui plain` for screen readers, scripts, pipes, and CI. Plain mode keeps
the same ordered runtime event stream as the TUI and writes it in the same script layout as `recite
run`: a label column for speakers and events, the words, and IDs or results on the right, with each
question asked on its own line. Piped output keeps one uncolored row per event and records every
answer; on a terminal the words wrap, color follows the settings below, and answers the terminal
already echoed are not repeated.

Interactive UI preferences live in `$RECITE_CONFIG`, `$XDG_CONFIG_HOME/recite/config.toml`, or
`~/.config/recite/config.toml`, not in project manifests:

```toml
[ui]
keymap = "standard"      # "standard" or "vim"
key_hints = "contextual" # "contextual", "compact", or "hidden"
color = "auto"           # "auto", "always", or "never"
contrast = "standard"    # "standard" or "accessible"

[play]
show_unavailable_choices = true
```

With `color = "auto"`, play disables color when `NO_COLOR` is present or `CLICOLOR=0`. `color =
"always"` overrides those environment variables, and `color = "never"` disables color. `contrast =
"accessible"` selects a higher-contrast TUI palette when color is enabled. Color is never the only
meaning carrier: selected choices keep a `>` marker, unavailable choices keep textual
unavailable/reason text, condition rows keep `yes`/`no` labels, and prompt, effect, transcript, and
footer labels remain visible without color.

Required play actions are reachable through typed input: choices accept ID or index, conditions
accept typed values, and blocking effects accept Enter or `ack`.

## A typical CI sequence

```bash
recite validate dialogue/
recite id check dialogue/
recite prose check dialogue/
recite validate dialogue/ --only metadata --schema schema/recite.schema.json
recite compile dialogue/ -o build/scenes.recitec --schema schema/recite.schema.json
recite project validate --fresh .
recite save impact --since v1.2.0 --check .
recite catalog status --check
recite trace build/scenes.recitec --block main --fixture tests/golden.toml
recite coverage build/scenes.recitec --block main --fixture tests/golden.toml \
  --require tests/coverage.toml
```

## Migration inspection

`recite import INPUT --from json|csv|twee|ink|yarn` prints a versioned JSON report and candidate
source. JSON/CSV requires `--mapping mapping.json`. Use `--schema manifest.json` to validate against
game declarations. See [import inspection](/migration/importer-boundaries/) for destination
handling, result states, partial conversion, stable import namespaces and cross-file target
mappings.
