# Structured CLI protocol

Recite's non-interactive commands support an opt-in machine-output boundary:

```text
recite validate [--schema SCHEMA] [--only markup|metadata] --format structured [--invocation-id ID] PATHS...
recite prose check --format structured [--invocation-id ID] PATHS...
recite fmt [--check] --format structured [--invocation-id ID] [PATHS...]
recite compile --output OUTPUT --format structured [--invocation-id ID] PATHS...
recite extract --format structured [--output OUTPUT] [--invocation-id ID] PATHS...
recite schema export --schema SCHEMA --output OUTPUT [--producer-kind KIND --producer-id ID] --format structured [--invocation-id ID]
recite run --format structured [--invocation-id ID] ASSET --block BLOCK --fixture FIXTURE
recite trace --format structured [--invocation-id ID] ASSET --block BLOCK --fixture FIXTURE
recite watch --format structured [--invocation-id ID] PROJECT-ROOT
recite block rename --format structured [--invocation-id ID] BLOCK NEW_NAME [PATHS...]
recite import --format structured [--invocation-id ID] INPUTS... --from FAMILY [--output DIR]
recite export --format structured [--invocation-id ID] [PROJECT-ROOT] --to TARGET [--output PATH]
```

The `command` field in every record is the command path as typed: `validate`, `prose check`, `fmt`,
`compile`, `extract`, `schema export`, `run`, `trace`, `watch`, `block rename`, `import` or
`export`.

The default output format remains the existing human CLI surface. `watch` is a streaming lifecycle
and does not use the finite two-record result contract.

## Version 1 envelope

Structured output is newline-delimited JSON on stdout. Every record is written and flushed before
the next record. A successful invocation, including one that finds invalid source content, has
exactly two records:

1. `command.started`, sequence `0`;
2. one terminal `command.result`, sequence `1`.

An operational failure has the same first record and a terminal `command.error`. Sequences are
zero-based and increase monotonically. Every record has `version: 1`, `event`, and `command`. When
supplied, the opaque caller-owned `invocation_id` is copied to both records. The protocol never
includes a process ID.

`command.result` has a typed command data object, a status, and an exit code:

- `success` and exit `0` mean the command completed successfully;
- `content_diagnostics` and exit `1` mean source or schema content was understood but failed
  validation. Diagnostics remain in the result data.

Clap syntax and argument errors happen before the structured protocol starts. They retain Clap's
existing process and presentation behaviour.

## Result data

The data object is selected by command, and its shape is coupled to the result status. A successful
`validate` contains typed `diagnostics`. `prose check` contains `diagnostics` and `fixes`; each fix
has the `diagnostic` index it resolves, its `file`, UTF-8 `start_byte` and `end_byte`, and the
`replacement` text, and any prose finding makes the status `content_diagnostics`. `fmt` contains
`diagnostics` from files it left alone because they have errors, the machine paths of the files it
rewrote in `formatted`, and with `--check` the files it would rewrite in `unformatted`; any
diagnostic or unformatted file makes the status `content_diagnostics`. When the formatter refuses
its own output for a file, the result is a `command.error` with operation `format` and code
`format_unsafe`, and nothing is written. A successful `compile` contains diagnostics and required
`artifact` metadata; a compile with content diagnostics contains diagnostics and no artifact. A
successful `extract` contains diagnostics and exactly one of artifact metadata (when `--output` is
supplied) or typed `entries`; an extract with content diagnostics contains diagnostics only. A
successful `schema export` contains diagnostics and required `artifact` metadata; invalid schema
input returns content diagnostics without an artifact and preserves any existing output. `run` and
`trace` return the deterministic runtime `trace` model; they do not return localised human run
lines. A successful `block rename` contains the old name in `from`, the new one in `to`, and the
machine paths of every file it rewrote in `edited`; a refusal is a `command.error` with operation
`rename_block` and code `block_unknown`, `block_ambiguous`, `block_name_taken`,
`block_name_invalid`, `block_unchanged` or `block_name_shared`, and project diagnostics that stop
the rename are returned as content diagnostics. A successful `import` contains the import `report`
and, when `--output` wrote one, the `project` folder's machine path; an invalid import, or a partial
one written without `--accept-partial`, returns its `report` as content diagnostics, and an invalid
`--schema` returns that schema's `diagnostics`. The protocol does not add redundant `valid`,
`compiled`, or `extracted` booleans: `status` and the command-specific data shape identify the
outcome.

When a Recite JSON project carries original names, `report.project.original_names` includes the
names that the import will write to `original-names.toml`. Writer compares the complete report
before publishing and refuses reports with fields it cannot interpret.

When staging an import in a temporary folder, pass `--guide-root FINAL_PROJECT` alongside `--output
STAGING_FOLDER`. Commands in `MIGRATION.md` will refer to the sources from the project's final
location. Only the staging folder is written.

Artifact metadata contains an exact machine path projection and `size_bytes`. It never contains
artifact bytes. Paths use `utf8` when representable and an exact platform byte or wide-unit encoding
when they are not.

Diagnostics use the locale-neutral `DiagnosticRecord` representation, including stable codes and
source spans. Human compatibility messages are not used to drive machine decisions.

### Structured export

Use `--to ink|json|twee|yarn` for a project conversion. Each project result includes the `target`,
the resolved `source_root` machine path, source and schema `diagnostics`, and a `report` with
`format_version: 1`. The report includes the following fields.

- `files` with output-relative `path` and `origins`. Each origin gives a project-relative source
  `path` and `blocks`, `lines`, and `choices` counts.
- `content_digest` identifies the reviewed output, including dialogue, translations and game code.
  It is the lowercase hexadecimal BLAKE3 digest of each relative UTF-8 path and its file bytes in
  report order (`files` then `game_files`), each prefixed by its little-endian 64-bit byte length.
- `game_files` with the output-relative paths of generated game code.
- `starts` with the exported conversation entry points.
- `items` containing a typed `diagnostic` and an `issue` of `changed` or `left_out`. Item spans are
  relative to `source_root` for project source files.

The `outcome` is `previewed` when no output was requested, `awaiting_acceptance` when a write needs
`--accept-partial`, or `written` after creating the new folder. The first two outcomes supply a
`suggested_output` machine path and a shell `write_command` for the person reviewing the report. A
completed write supplies the `project` machine path. `awaiting_acceptance` returns
`content_diagnostics` and exit 1. A source or schema failure returns `content_diagnostics` with just
`diagnostics`.

Use `--to script` for a readable script. The result includes `target: "script"` and `diagnostics`.
With no output path, the `rendered` outcome includes `markdown`; with a Markdown or HTML output
path, the `written` outcome includes `artifact` metadata.

Structured export never prompts. A missing `--to` produces `command.error` with code
`export_target_missing`. An option that conflicts with the chosen target produces `export_option`.

## Operational errors

`command.error` has `status: "failure"`, exit `1`, and an error object with stable `category`,
`code`, and `operation` fields. Where applicable it also contains exact `path`, `related_path`, and
typed `details`. Categories distinguish input, I/O, schema, compilation, asset, fixture, runtime,
localisation, configuration, serialisation, and other stable failure classes. Errors are mapped from
typed CLI failures rather than parsed display text.

Structured mode writes protocol records only to stdout and does not leak human diagnostics or
localised run output to stderr. A broken output pipe is handled as the normal CLI write failure;
callers should treat an incomplete stream as non-conforming rather than trying to recover from a
partial record.

## Structured `watch`

`watch` emits version-1 NDJSON records, flushing each record before continuing:

1. `watch.started`;
2. for each build attempt, `watch.build.started` (with `trigger: "initial"` or `trigger:
   "input_changed"`) followed by exactly one `watch.build.completed`;
3. `watch.waiting` after every non-terminal attempt;
4. `watch.cancel.requested` when a valid cancellation control is received; and
5. `watch.stopped` when the process exits.

Build completion data is an explicit CLI projection. It contains the build `generation` and optional
`snapshot_generation` (null for preparation-only diagnostics), sorted, deduplicated project-relative
`inputs`, locale-neutral `diagnostics`, exact machine path plus `size_bytes` for published
`artifacts`, typed `publication`, `recovery`, `freshness`, and `cancellation` values, and
`restart_guidance: {"type":"host_policy_required","decision":"unspecified"}`. Compiler fingerprints,
candidate bytes, process IDs, wall-clock values, and telemetry are not wire data. Human watch output
and debounce/generated-output filtering are unchanged.

Preparation-only diagnostics use `snapshot_generation: null`, `publication:
{"type":"not_attempted","reason":"preparation_failed"}`, and the sorted inputs known before
preparation. Recoverable preparation or host build failures use the tagged `operational_failure`
outcome and retain their typed error; they do not claim that publication occurred. A
post-publication freshness failure is tagged `freshness_failure` while retaining the published
outcome and any recovery records. Unknown future lifecycle or publication variants remain explicitly
tagged `unknown` rather than being treated as a successful or failed publication.

The process-scoped stdin control transport is also versioned NDJSON. A caller may request
cancellation with:

```json
{ "version": 1, "command": "watch", "action": "cancel" }
```

When the command was started with `--invocation-id`, the control may include a matching
`invocation_id`; a mismatched control is reported as a typed, recoverable `watch.control.error`.
Malformed, unsupported-version, unsupported command/action, and mismatched controls are recoverable
and do not stop the watch. EOF is not cancellation. A valid cancellation wakes an idle watcher and
cooperatively cancels an active build through the shared build control. Notify failures are
similarly reported as typed recoverable records. Startup, stream, and fatal watch failures are typed
in the terminal `watch.stopped` record. No OS signal transport is implied.

## Command names and error operations

`StructuredCommand` in `recite-protocol` is the closed set of commands that speak this protocol. It
owns two things for each command: the wire `command` string above, and the `ErrorOperation` reported
when the command itself fails. Both are exhaustive matches, and so is the classification of every
CLI command as structured or human-only, so the compiler rejects a new command, or a structured `id`
or `project` command, until its name and operation are chosen. A test checks that every wire name is
a real command path in the CLI tree.

`ErrorOperation` names failure stages (`export_schema`, `validate_project`), not commands, and is
projected to the editors with `just editor protocol`. A command rename does not rename an operation.
