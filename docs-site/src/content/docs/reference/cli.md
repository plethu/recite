---
title: CLI
description: Reference for the shipped recite CLI commands.
---

The `recite` binary is the headless surface of the toolchain: everything a CI job, a writer, or an
engine build step needs without an editor or adapter. This page covers common commands; `recite
--help` lists every command and flag.

Path arguments accept one or more `.recite` files or directories. `PROJECT_ROOT` is any directory in
a project; Recite locates `recite.project.toml` there or above. Validation commands emit structured
diagnostics with stable codes; runtime and filesystem failures exit non-zero.

## Command map

Top-level commands operate on dialogue source or compiled assets; grouped commands manage IDs,
prose, catalogues, recordings, schemas, projects, and saves:

| Group       | Commands                                                                                                                                                                         |
| ----------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `id`        | `check`, `assign`, `rename`, `reassign`                                                                                                                                          |
| `prose`     | `check`                                                                                                                                                                          |
| `catalog`   | `status`, `refresh`                                                                                                                                                              |
| `recording` | `status`, `export`, `import`                                                                                                                                                     |
| `schema`    | `inspect`, `export`, `check`                                                                                                                                                     |
| `project`   | `validate`, `upgrade`                                                                                                                                                            |
| `save`      | `impact`, `inspect`                                                                                                                                                              |
| Top-level   | `new`, `validate`, `fmt`, `compile`, `upgrade`, `extract`, `watch`, `run`, `trace`, `coverage`, `report`, `export`, `stats`, `play`, `bench`, `import`, `explain`, `completions` |

Run `recite <group>` to list its commands, or `recite <group> <command> --help` for full flag help.

Release downloads do not include `bench`, which measures a project's compile and runtime cost. To
install `recite` with `bench`, run `cargo install recite --features bench`.

### Project manifest defaults

Inside a project, commands read the nearest `recite.project.toml` automatically (explicit flags
always override defaults):

| Commands                                                                                                             | Default input                                                                              | Uses `[project].schema` | Default start block         |
| -------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ | ----------------------- | --------------------------- |
| `validate`, `compile`, `extract`                                                                                     | Project source roots (minus `[discovery].excludes`)                                        | Yes                     | —                           |
| `id check`, `id assign`, `prose check`                                                                               | Project source roots (minus `[discovery].excludes`)                                        | —                       | —                           |
| `project validate`, `upgrade`, `watch`, `bench`, `schema check`, `schema bindings`, `catalog`, `recording`, `report` | Current directory's project                                                                | From manifest           | —                           |
| `run`, `trace`, `coverage`, `play`                                                                                   | The scene's asset (every scene's for `coverage`; the project, built in memory, for `play`) | —                       | Block of the matching scene |

Cross-file targets such as `src/objects.recite::objects` always resolve from the project root, so
`recite validate .`, `recite validate src`, and `recite validate src/arrival.recite` agree.

## Starting a project

### `recite new [PATH]`

Creates a working project in `PATH` (or the current directory): `recite.project.toml`,
`src/main.recite`, a headless fixture under `tests/`, a `.gitignore` for `build/`, and a `README.md`
listing the check loop, unless the folder has a README already. Refuses before writing if any of the
other files already exist. See [First Scene](/getting-started/first-scene/).

## Authoring checks

### `recite validate [--schema <SCHEMA>] [--only <CATEGORY>] [PATHS]...`

Validates dialogue syntax, structure, and targets without writing compiled output. With `--schema`,
also checks metadata, markup, and declarations. `--only markup` or `--only metadata` filters to one
category (syntax errors are always reported; `--only metadata` requires a schema).

### `recite prose check [--fix [--dry-run]] [PATHS]...`

Checks spelling and grammar in line and choice prose using `[prose]` in the nearest
`recite.project.toml`, ignoring headers, IDs, and syntax. Findings carry `RECITE_PROSE` codes and
exit 1 when any are reported (`validate` and `compile` do not run prose checks). `--fix` corrects
misspellings that have exactly one suggestion, writing each file at once, then reports what is left;
`--dry-run` lists those corrections without writing. See
[checking spelling and grammar](/guides/prose-checking/).

### `recite fmt [--check] [PATHS]...`

Formats `.recite` files, or the project's sources when no paths are given. Only whitespace changes,
so prose, comments and IDs keep their text. Files with errors are skipped. `--check` writes nothing
and fails if any file needs formatting. The indent comes from the nearest `recite.project.toml`:

```toml
[format]
indent = 2 # or 4, or "tab"
```

### `recite id check [--since <REF>] [--allow-removed <ID>]... [PATHS]...`

Checks for missing, malformed, or duplicate line and choice IDs. With `--since`, fails if any ID
present at that git revision disappeared—use your last release tag and pass `--allow-removed <ID>`
for intentional removals. Moving a line to another file keeps its ID. Fails cleanly if the revision
is unavailable (for example, in a shallow CI clone without tags).

### `recite id assign [--dry-run | --check] [PATHS]...`

Appends generated stable IDs to lines and choices that lack one, never rewriting existing IDs.
Leaves all files untouched if syntax errors or malformed IDs exist. `--dry-run` prints planned IDs
(`path:line  @id  header`) without writing; `--check` fails in CI if any header lacks an ID.

### `recite id rename <ID|PATH:LINE> <NEW_ID> [PATHS]... [--catalog <PATH>]...`

Renames a stable ID and its matching PO `msgctxt` entries (`old_id` and `old_id&variant`, including
obsolete `#~` and previous `#|` entries) in one edit, and in any project fixtures that list it.
Select duplicates by `PATH:LINE`. Refuses malformed IDs, IDs containing `&`, `:`, or `/`, or IDs
already in use, leaving all files untouched on failure. After a release, acknowledge the old ID with
`--allow-removed` in `id check --since`.

### `recite id reassign <ID|PATH:LINE> [PATHS]... [--catalog <PATH>]...`

Assigns a freshly generated stable ID with the same safety checks, catalogue updates and fixture
updates as `id rename`. Useful for resolving a duplicate ID across branches: pass `PATH:LINE` to
update only the duplicate header while leaving existing catalogue entries on the original.

### `recite block rename <BLOCK|FILE::BLOCK> <NEW_NAME> [PATHS]...`

Renames a block, a beat of a scene, as an editor's rename does: the `::` header and every divert to
it, but never prose that happens to contain the name. In a project it also renames the block where
`recite.project.toml` starts a scene and where an older fixture's `[choices]` table names it. Name
the file as `FILE::BLOCK` when more than one defines the block. Refuses a name that's taken, isn't a
valid block name, or is unchanged, and a shared name the manifest or a fixture mentions, leaving
every file untouched. Coverage requirement files passed with `--require` aren't part of the project,
so update a block named there by hand. `--format structured` reports the files it rewrote.

## Schema

### `recite schema inspect <SCHEMA>`

Prints a deterministic JSON summary of a `.toml` standalone schema or `.json` generated manifest to
stdout, preserving typed ownership, freshness, and provenance without running producers or writing
files.

### `recite schema export --schema <SCHEMA> --output <OUTPUT>`

Keep the standalone schema in `schema.toml`. If your project references a generated JSON manifest,
export it to `schema.json` and keep that path in `[project].schema`.

```sh
recite schema export --schema schema.toml --output schema.json
```

Validates a standalone schema TOML or manifest JSON and writes canonical manifest JSON (replacing
`--output` only after validation; refuses in-place overwrite). Pass paired `--producer-kind <KIND>
--producer-id <STABLE-ID>` flags for engine schema producers, and `--format structured` for NDJSON
tool integration.

### `recite schema check [PROJECT_ROOT]` or `--expected <EXPECTED> --actual <ACTUAL>`

Checks whether a committed schema manifest matches a fresh export. Against a project, runs the
producer declared in `recite.producer.toml` into a temporary file, compares it against
`[project].schema`, and deletes the staging file. With `--expected` and `--actual`, compares those
two files directly for CI drift checks.

### `recite schema bindings [PROJECT_ROOT]`

Writes a type for each effect and condition in the project's schema to the paths under
`[bindings.unity]`, `[bindings.godot]` and `[bindings.typescript]` in `recite.project.toml`. See
[Unity](/adapters/unity/#effects-and-conditions), [Godot](/adapters/godot/#effects-and-conditions)
and [JavaScript](/adapters/javascript/#effects-and-conditions).

## Building

### `recite compile --output <OUTPUT> [--schema <SCHEMA>] [PATHS]...`

Compiles validated source into a deterministic flat `.recitec` asset. Identical inputs and compile
options produce byte-identical output.

### [Upgrade the current project](#upgrading-recite)

Run `recite upgrade` to migrate project sources and convert legacy compiled assets.

### `recite project validate [--fresh] [PROJECT_ROOT]`

Validates `recite.project.toml`, its referenced `.recitec` assets, the dialogue sources, and the
fixtures selected by `[discovery].fixtures` (without running them). With `--fresh`, it checks only
the manifest and whether compiled assets match current source fingerprints, schema fingerprint, and
compiler version. Use it in CI to catch stale builds.

### `recite watch [--baseline <REF|ASSET>] [PROJECT_ROOT]`

Watches project files and rebuilds manifest assets on save while leaving the previous `.recitec` in
place on error. With `--baseline` (or `[saves].baseline` in `recite.project.toml`), prints a `save
impact` summary after each successful rebuild.

## Saves

See [Patching a shipped game](/guides/patching-saves/) for full resume and fallback rules.

### `recite save impact [OPTIONS] [CANDIDATE]`

Tests restoring a save from every save point in the baseline against `CANDIDATE` (a `.recitec` file
or project root, defaulting to `.` built in memory).

- `--baseline <ASSET>` / `--since <REF>`: compare against a compiled file or git revision (defaults
  to `[saves].baseline`).
- `--check`: exit non-zero if any save falls back outside blocks named by `--allow-fallback
  <BLOCK>`.
- `--format text|json`: print counts and fallback locations (or every save point as JSON).

### `recite save inspect [--asset <ASSET>] [--format text|json] <SAVE>`

Decodes a saved session without running the game: asset, block, position, waiting prompt or blocking
effect, and deferred effects. Add `--asset` to test how the save restores against a specific build.
Output contains stable IDs and effect names only, never line text.

## Localisation and voice

### `recite extract [--output <OUTPUT>] [--schema <SCHEMA>] [PATHS]...`

Extracts gettext POT entries keyed by stable `msgctxt` IDs, with file, block, and speaker comments
for translators.

### `recite catalog status [PROJECT_ROOT] [--catalog <PATH>]... [--check] [--format text|json]`

Lists missing, untranslated, fuzzy/unreviewed, and `source changed` entries across
`[discovery].catalogs` and `--catalog` without writing files. `--check` exits 1 when anything needs
attention; `--format json` emits a deterministic CI report.

### `recite catalog refresh [PROJECT_ROOT] [--catalog <PATH>]...`

Updates catalogues from current source: adds new entries untranslated, marks removed entries
obsolete, and marks reworded entries fuzzy with the old source preserved (never marks entries
reviewed). Fails without writing any file if one catalogue cannot be refreshed.

### `recite recording status [PROJECT_ROOT] [--locale <LOCALE>] [--check] [--format text|json]`

Reports voice-recording status in the source language or one locale (`--check` fails on `to record`,
`stale`, or `obsolete`; `--format json` adds per-block and per-speaker counts):

| State       | Meaning                                                                    |
| ----------- | -------------------------------------------------------------------------- |
| `to record` | Reviewed line with no take yet                                             |
| `recorded`  | Take imported, awaiting approval                                           |
| `approved`  | Take approved for shipping                                                 |
| `unvoiced`  | Line excluded from voice recording                                         |
| `stale`     | Text, speaker, or `[recording].direction` metadata changed after recording |
| `not ready` | Translation is missing or unreviewed                                       |
| `obsolete`  | Line was removed from source                                               |

### `recite recording export [PROJECT_ROOT] [OPTIONS]`

Exports studio handoff scripts (`--locale`, repeatable `--block` and `--state`, `--handoff <NAME>`,
`--format csv|json`, `--output <PATH>`). Defaults to `to record` and `stale` lines and writes
columns for ID, block, location, speaker, direction, text, revision, and empty `take`, `by`, `date`,
and `note` fields.

### `recite recording import <FILE> [PROJECT_ROOT] [OPTIONS]`

Validates a returned CSV/JSON handoff (`--locale`, `--format csv|json`, `--apply`) and refuses
unknown lines, wrong locales, duplicates, lines edited since handoff, untranslated lines, and
missing audio files. Writes `recording/<locale>.toml` (or `recording/source.toml`) only with
`--apply` when every row passes.

## Running and coverage

### `recite run [--block <BLOCK>] [--fixture <FIXTURE>] [ASSET]`

Runs a compiled asset headlessly using a TOML fixture supplying choice IDs, condition values, and
effect acknowledgements. Prints a readable script with `>` marking chosen replies and stable IDs on
the right. Fails if the fixture is missing an input, if the next choice isn't on offer, or if any
are left over at the end, and says where.

Inside a project, the fixture defaults to the one `[discovery].fixtures` selects. The asset and
start block default to those of the scene the fixture names with `[dialogue] scene`. A fixture that
names no scene uses the asset the project's scenes share. If more than one fixture or asset matches,
`run` lists them so you can pass one.

### `recite trace [--metrics] [--block <BLOCK>] [--fixture <FIXTURE>] [ASSET]`

Outputs the headless run as deterministic JSON for snapshot tests and CI, with the same defaults as
`run`. `--metrics` adds timing and execution counters (not snapshot-stable).

### `recite coverage [OPTIONS] [--fixture <FIXTURE>]... [ASSET]`

Runs all given fixtures (or `[discovery].fixtures` globs when `--fixture` is omitted) and reports
which blocks, lines, choices, and `:if`/`:else`/`:match` arms were reached—plus anything missed by
those fixtures. Runs that fail, miss an input, or hit `--max-steps` (default 10,000) still produce a
partial report. Without an asset, it reports every scene in `recite.project.toml`, each from its own
start block with the fixtures that name that scene. Fixtures that name no scene run in every scene.
Each scene reports only the blocks it can reach. Blocks no scene can reach appear at the end. A
`--require` item passes if any scene's fixtures visit it. `--block` and `--format json` then require
a project with one scene, or an explicit asset.

Branch arms have no stable ID and are named by source location (`src/bounty.recite:25:1#else`). Pass
`--format json` for a fingerprinted `coverage/1` report, or `--require coverage.toml` to fail CI if
any required unit goes unvisited (required choices must be selected, not just offered):

```toml title="coverage.toml"
blocks = ["accept_job"]
lines = ["bounty_warn"]
choices = ["bounty_accept"]
arms = ["src/bounty.recite:25:1#else"]
```

Unreachable items are listed separately, with warnings on stderr saying why. In JSON, each item has
`reachable` and warnings are in `diagnostics`. Warnings do not change the exit code.

`--generate-missing` writes fixtures for reachable uncovered items into the folder
`[discovery].fixtures` selects from. It never overwrites existing files. It requires a project and
cannot be used with an asset, `--block` or `--fixture`.

### `recite play [OPTIONS] [--scene <SCENE>] [--block <BLOCK>] [PATH]`

Interactive playback for writers. Builds a project folder in memory (or loads a `.recitec` asset)
without writing files. Supports `--scene`, `--block`, `--keymap standard|vim`, `--locale`, and
repeatable `--catalog LOCALE=PATH`.

`--record <FIXTURE>` saves your choices and condition values as a fixture once the scene reaches
END. If the fixture exists, it plays what it can and asks you for the rest. Without a `PATH`, it
plays the project the fixture is in rather than the current directory. It refuses to record a
fixture if `--block` isn't where the fixture's scene starts.

When the scene reaches END, press `r` to play it again from the block it started at, or Enter or `q`
to quit. The line-based player asks only when someone is typing; with piped input it ends as before.

| `--ui` mode      | Interactive TTY                                              | Piped / non-TTY                                        |
| ---------------- | ------------------------------------------------------------ | ------------------------------------------------------ |
| `auto` (default) | Launches TUI                                                 | Falls back to `plain`                                  |
| `tui`            | Launches TUI                                                 | Fails if not a TTY                                     |
| `plain`          | Line-by-line script prompt (screen-reader friendly, wrapped) | One uncoloured row per event with every input recorded |

User UI preferences live in `$RECITE_CONFIG`, `$XDG_CONFIG_HOME/recite/config.toml`, or
`~/.config/recite/config.toml`:

```toml title="config.toml"
[ui]
keymap = "standard"      # "standard" or "vim"
key_hints = "contextual" # "contextual", "compact", or "hidden"
color = "auto"           # "auto", "always", or "never"
contrast = "standard"    # "standard" or "accessible"

[play]
show_unavailable_choices = true
```

`color = "auto"` respects `NO_COLOR` and `CLICOLOR=0`. Colour never carries meaning alone: selected
choices keep `>`, unavailable choices print their reason, condition rows print `yes`/`no`, and every
action works via typed input (choice ID or index, typed condition values, Enter or `ack` for
blocking effects).

## Scripts

### `recite export [PROJECT_ROOT] --to script [-o <OUTPUT>] [OPTIONS]`

Writes a project's dialogue as a readable script for table reads and recording sessions. The output
file's extension picks the format: `.md` or `.html`. Without `-o`, it prints Markdown. For a PDF,
print the HTML from a browser.

`--locale` writes a translation. Untranslated text stays in the source language and is marked.
`--scene` limits the script to blocks a scene can reach, and `--block` to single blocks. Both can be
repeated.

### `recite export [PROJECT_ROOT] --to ink|json|twee|yarn [-o <OUTPUT>] [OPTIONS]`

Run `recite export` in a terminal to choose a target. In automation, pass `--to` explicitly.

Project export previews the conversion and prints a write command. Pass `-o` to write to a new
folder. A partial conversion needs confirmation in a terminal or `--accept-partial` in automation.
Use `--format structured` for newline-delimited JSON on stdout. `--game unity` adds game code for
Ink or Yarn Spinner, and `--game typescript` adds it for Ink. See
[exporting a project](/migration/exporting/).

### `recite stats [PROJECT_ROOT] [--locale <LOCALE>] [--scene <SCENE>]... [--block <BLOCK>]... [OPTIONS]`

Counts words per speaker and in the player's choices, estimates reading time and lists the longest
stretches without a choice. `--pace` sets the reading speed in words a minute (default 183) and
`--longest` how many stretches to list (default 5). `--format json` writes JSON.

## Reviewing a change

### `recite report --since <REF> [--format text|markdown|json] [PROJECT_ROOT]`

Builds the project at `REF` and as it is now, then summarises the changes for a reviewer:

- lines and choices added, revised or removed, matched by stable ID
- removed IDs, whose translations and saves no longer match
- how many save points still resume, and the blocks where saves fall back
- new or revised lines and choices that no fixture in `[discovery].fixtures` reaches, and how many
  branch arms the fixtures take
- how many entries in each catalogue need translation or review

When the manifest, schema and sources are the same at `REF`, it reports that no dialogue changed
without building either side.

`--format markdown` writes a pull request comment; see
[Working as a team](/guides/team-workflow/#summarise-a-pull-request). The command fails only when it
can't build the report, not on what the report shows; use the commands it draws on, such as `save
impact --check`, as gates.

## Typical CI sequence

```bash
recite validate dialogue/
recite fmt --check dialogue/
recite id check dialogue/ --since v1.2.0
recite prose check dialogue/
recite validate dialogue/ --only metadata --schema schema.json
recite compile dialogue/ -o build/scenes.recitec --schema schema.json
recite project validate --fresh .
recite save impact --since v1.2.0 --check .
recite catalog status --check
recite trace build/scenes.recitec --block main --fixture tests/golden.toml
recite coverage build/scenes.recitec --block main --require tests/coverage.toml
```

## Upgrading Recite

From anywhere in the project, preview the plan and then apply it.

```sh
recite upgrade --dry-run
recite upgrade
```

Recite finds the nearest `recite.project.toml`, plans the project migrations, and converts the
legacy assets named by the manifest's scenes. It validates current assets and keeps their bytes
unchanged. Conversion preserves the original asset's save identity. Run `recite compile` separately
to build missing assets or pick up edited source.

Before applying changes, Recite creates rollback hard links for the text files it will edit. If the
filesystem cannot create those links, the upgrade stops before changing any files. The dry run skips
this step because it writes nothing.

Without a manifest, the command checks only `.recitec` files in the current directory.

Recite can use a matching standalone schema TOML when the configured export identifies the same
standalone producer and source. Author declarations in `schema.toml`. Projects that reference a
generated `schema.json` keep that reference, and the upgrade refreshes the export when it edits the
TOML. Use `--schema-source` to select the authoring file explicitly when discovery cannot identify
it.

Use `recite upgrade FILE.recitec` to convert one file without project discovery. In this mode, `-o
FILE` writes to a different file in an existing directory. An existing output is accepted only when
its bytes already match.

On Windows, project text is written only to a stage whose access controls match the original. If
they cannot be matched, the upgrade stops before publishing assets. Windows preserves attributes
such as named streams when publishing from that stage.

If an upgrade fails after publishing text, Linux can restore an earlier file by exchanging it with
its recovery link and checking the displaced version. If it detects a concurrent save or cannot make
a safe exchange, it keeps recovery files. Windows and macOS keep recovery links for earlier
replacements. Compare the current files with the reported recovery files before restoring anything.

For binaries on Windows, in-place replacement preserves the destination file's discretionary ACL.
The owner SID or mandatory integrity label may change, and the temporary copy inherits directory
access. For assets that rely on those protections, use the explicit file mode with `--output` in a
suitably protected directory.

| Migration         | Rewrites                                                                                                                                                                                                                                                                                                                                               |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `inputs`          | Lines and choices that use `bind=(name:type=$value)`: `{name}` becomes `{value}`, and a plural line's count becomes `plural=value`.                                                                                                                                                                                                                    |
| `argument-names`  | Conditions and effects that take two unnamed arguments of the same type get names, such as `transfer(from=bay_two, to=bay_four)`. Run it before you reorder the schema, because it uses the current order.                                                                                                                                             |
| `fixture scenes`  | Fixtures that name no scene get `[dialogue] scene`: the project's only scene, or the only scene where the fixture has a choice for every prompt it reaches. A fixture that could run in several scenes, or in none, is listed so you can add `scene` yourself.                                                                                         |
| `fixture choices` | The `[choices]` table in a fixture becomes a list in play order, `choices` under `[dialogue]`. A fixture that doesn't play to the end is reported with the reason, so you can finish it with `recite play --record`.                                                                                                                                   |
| `preview results` | In Rust, `ConditionAnswer` becomes `PreviewConditionResult`, `PreviewCommand::Answer { answer, .. }` becomes `PreviewCommand::Resolve { result, .. }`, `PreviewSession::answer` becomes `resolve`, and `PreviewConditionResult::from_answer(&x)` becomes `x.clone()`. `session.answer(…)` changes only in files that import `recite_runtime::preview`. |

The Rust migration edits files in the project's Cargo workspace, or in the project folder if there
isn't one. It matches names, not types, so check its changes with `--dry-run` first, and run `cargo
fmt` and `cargo check` afterwards.

## Migration inspection

`recite import` on its own asks what to import, step by step. Use `recite import INPUTS...` to
preview a file or folder. If you write to a temporary folder before moving the project, pass
`--guide-root FINAL_PROJECT` with `--output` to keep the paths in `MIGRATION.md` valid after the
move. You can choose the format with `--from json|csv|twee|ink|yarn|articy`. For
[articy:draft X](/migration/articy/), pass `--from articy` and the manifest. Flat JSON and CSV
records need a field mapping. A Recite JSON project carries its own schema.

Use `--output <DIR>` to write a new project. Review any losses before adding `--accept-partial`. The
`--schema` option checks speakers and declarations. Add `--game unity|godot|typescript` for game
code to handle variables, conditions and effects.

For Ink, Twine and Yarn Spinner, `--check <PROJECT>` lists each line or choice missing or changed in
the imported project. Use `--format structured` for JSON records. See
[importing a project](/migration/importer-boundaries/).

## Shell completions

### `recite completions <SHELL>`

Prints a completion script for `bash`, `zsh`, `fish`, `powershell` or `elvish` to standard output,
covering every command, subcommand and flag with its help text. See
[Install](/getting-started/install/#shell-completions) for where each shell loads it from.
