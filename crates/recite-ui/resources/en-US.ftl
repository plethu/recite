cli-help-about = Compile, check and preview branching dialogue.
cli-help-usage-heading = Usage:
cli-help-commands-heading = Commands
cli-help-arguments-heading = Arguments
cli-help-options-heading = Options
cli-help-machine-output-heading = Output for tools
cli-help-arg-invocation-id = Identifier to copy into each structured record
cli-help-command-validate = Validate dialogue source without writing compiled output
cli-help-command-compile = Compile dialogue source to a flat .recitec asset
cli-help-command-extract = Extract gettext POT entries
cli-help-command-id = Check, assign and rename stable line and choice IDs
cli-help-command-project = Validate a project, check its compiled assets are current, or upgrade it for Recite's breaking changes
cli-help-command-schema = Inspect, export and freshness-check schema manifests
cli-help-command-prose = Check spelling and grammar in dialogue prose
cli-help-command-prose-check = Report spelling and grammar findings in dialogue and choice prose
cli-help-arg-prose-check-format = Select human-readable or version-1 newline-delimited structured output
cli-help-arg-prose-check-invocation-id = Caller-owned identifier copied into each structured protocol record
cli-help-arg-prose-fix = Apply the spelling fixes that have exactly one suggestion, and report the rest
cli-help-arg-prose-dry-run = With --fix, list the fixes without writing them
cli-prose-fixed = fixed {$location}  {$from} → {$to}
cli-prose-would-fix = would fix {$location}  {$from} → {$to}
cli-help-command-fmt = Rewrite .recite files in the canonical layout, changing only whitespace
cli-help-arg-fmt-check = Change nothing; fail when any file is not in the canonical layout
cli-fmt-formatted = formatted {$path}
cli-fmt-would-format = would format {$path}
cli-fmt-summary = { $count ->
        [one] formatted {$changed} of {$count} file
       *[other] formatted {$changed} of {$count} files
    }
cli-fmt-unformatted-check = { $count ->
        [one] {$count} file is not formatted; run `recite fmt` to format it
       *[other] {$count} files are not formatted; run `recite fmt` to format them
    }
cli-fmt-already-formatted = { $count ->
        [one] {$count} file, already formatted
       *[other] {$count} files, already formatted
    }
cli-help-arg-only = Report only this diagnostic category; syntax errors are always reported
cli-help-command-id-check = Report stable line and choice ID diagnostics
cli-help-command-id-assign = Append generated stable IDs to line and choice headers that have none
cli-help-arg-ids-dry-run = List the IDs that would be added without changing any file; a later run generates new ones
cli-help-arg-ids-check = Change nothing; fail when any line or choice has no stable ID, listing where
cli-help-command-project-validate = Validate recite.project.toml and referenced compiled assets
cli-help-arg-project-fresh = Check only that compiled assets are fresh
cli-help-command-schema-inspect = Inspect standalone TOML or generated schema JSON as deterministic machine-readable JSON
cli-help-command-schema-export = Export a validated canonical schema manifest for engine tooling
cli-help-command-explain = Explain a stable diagnostic code
cli-help-command-new = Create a project with a first scene and a fixture that plays it
cli-help-arg-new-path = Folder for the project; created if missing. Existing files are never overwritten
cli-help-command-watch = Watch project inputs and rebuild manifest assets
cli-help-command-run = Run a compiled asset headlessly with fixture data
cli-help-command-trace = Emit deterministic JSON for a headless fixture run
cli-help-command-play = Play a project or compiled asset interactively
cli-help-command-bench = Generate benchmark scale reports for fixtures or a project root
cli-help-arg-paths-project = .recite files or directories to read; defaults to the sources of the project here
cli-help-arg-since = Git revision whose stable IDs must still exist, such as the last release tag
cli-help-arg-allow-removed = Stable ID intentionally removed since --since; repeat for each ID
cli-help-arg-schema = Generated schema manifest JSON
cli-help-arg-schema-project = Generated schema manifest JSON; defaults to the project's [project].schema
cli-help-arg-schema-inspection = Standalone Recite schema TOML or generated schema manifest JSON
cli-help-arg-project-root = Folder in the project; defaults to here, and finds recite.project.toml in it or above
cli-help-arg-diagnostic-code = Stable diagnostic code, such as RECITE_PARSE001
cli-help-arg-output-compile = Write flat compiled asset bytes to this path; leave it out in a project to rebuild its scenes' assets
cli-help-arg-output-extract = Write POT output to this path instead of stdout
cli-help-arg-output-schema = Write the generated schema manifest JSON to this path
cli-help-arg-producer-kind = Engine producer kind that owns this generated manifest
cli-help-arg-producer-id = Stable engine registration or resource ID, independent of file path
cli-help-arg-asset-run = Flat .recitec asset to run; defaults to the one asset the scenes in recite.project.toml use
cli-help-arg-asset-play = Project folder or compiled .recitec asset to play; defaults to the project here, built in memory
cli-help-arg-scene = Project scene to play; defaults to the first scene in recite.project.toml
cli-help-arg-play-record = Save this play as a fixture; if the file exists, it answers what it can and asks you for the rest
cli-help-arg-block = Block ID to start from
cli-help-arg-block-project = Block to start from; defaults to the block of the project scene that uses this asset
cli-help-arg-fixture = TOML fixture with conditions, choices, and effect options; defaults to the one fixture [discovery].fixtures selects
cli-help-arg-metrics = Add timing, event counts and saved-session size to the trace; these fields are not snapshot-stable
cli-help-arg-ui = Interactive UI mode
cli-help-arg-keymap = TUI keymap. Overrides [ui].keymap in the user config file
cli-help-arg-dialogue-locale = Dialogue content locale to preview through the runtime locale provider
cli-help-arg-dialogue-catalog = Dialogue gettext catalog mapping in LOCALE=PATH form. Repeatable
cli-help-arg-bench-target = Project folder, `synthetic` for the --scale fixtures, or one fixture such as `small` or `realistic:v1-pack`
cli-help-arg-bench-scale = Synthetic fixture scale; repeat to select multiple scales
cli-help-arg-bench-group = Benchmark group; repeat to select multiple groups
cli-help-arg-bench-format = Output format for benchmark reports
cli-help-arg-bench-output = Write the benchmark report to this path
cli-help-arg-bench-baseline = Benchmark JSON report to compare against
cli-help-arg-bench-samples = Number of samples per benchmark
cli-help-command-lsp = Start the Recite language server
cli-help-arg-lsp-stdio = Communicate over standard input and output (the default)
cli-help-command-completions = Print a shell completion script for recite
cli-help-arg-completions-shell = Shell to complete for: bash, zsh, fish, powershell or elvish
cli-help-arg-help = Print help
cli-help-arg-version = Print version

explain-code = {$code}
explain-category = {$category} diagnostic
explain-meaning = {$meaning}
explain-common-causes = Common causes
explain-how-to-fix = How to fix
explain-list-item = {"  "}• {$item}

cli-help-command-schema-check = Check that the project schema matches what its producer exports now
cli-help-command-schema-bindings = Write a type for each effect and condition in the project's schema
cli-help-arg-schema-fresh-root = Project whose declared schema is checked against a fresh export from its registered producer
cli-help-arg-schema-check-expected = Previously exported manifest containing expected producer fingerprints
cli-help-arg-schema-check-actual = Current producer export to compare with the expected manifest
cli-help-group-authoring = Authoring checks
cli-help-group-building = Building
cli-help-group-localisation = Localisation
cli-help-group-running = Running
cli-help-group-scripts = Scripts
cli-help-group-help = Help
cli-success-ok = ok
cli-note-label = note
cli-success-files = { $count ->
        [one] { $count } file
       *[other] { $count } files
    }, no diagnostics
cli-success-project = project, no diagnostics
cli-project-created = created a project in {$path}
cli-project-next = next: {$command}
cli-success-compiled = { $count ->
        [one] { $count } file
       *[other] { $count } files
    } → {$output}
cli-success-extracted = { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    } → {$output}
cli-ids-assigned = { $count ->
        [one] assigned { $count } stable ID in {$files}
       *[other] assigned { $count } stable IDs in {$files}
    }
cli-ids-planned = { $count ->
        [one] would assign {$count} stable ID; nothing was written
       *[other] would assign {$count} stable IDs; nothing was written
    }
cli-ids-missing-check = { $count ->
        [one] {$count} line or choice has no stable ID; run `recite id assign` to add it
       *[other] {$count} lines and choices have no stable ID; run `recite id assign` to add them
    }
cli-ids-none-missing = every line and choice already has a stable ID
cli-ids-removed = stable ID `@{$id}` from {$reference} is missing; restore it or pass --allow-removed {$id}
cli-help-command-id-rename = Rename a stable ID and every dialogue catalogue context keyed on it
cli-help-command-id-reassign = Give one line or choice a freshly generated stable ID, as duplicate-ID repair does
cli-help-arg-id-target = Stable ID to change, or PATH:LINE of the header that carries it
cli-help-arg-new-id = New stable ID, with or without its leading @
cli-help-arg-id-paths = .recite files or directories forming the whole project; defaults to the sources of the nearest recite.project.toml
cli-help-arg-catalog = Dialogue PO catalogue to update in addition to [discovery].catalogs. Repeatable
cli-ids-renamed = renamed `@{$from}` to `@{$to}` and { $count ->
        [one] { $count } catalogue context
       *[other] { $count } catalogue contexts
    }
cli-ids-renamed-fixtures = updated { $count ->
        [one] { $count } fixture
       *[other] { $count } fixtures
    }
cli-ids-reassigned-duplicate = reassigned one header from duplicated `@{$from}` to `@{$to}`; catalogues stay with the remaining header
cli-ids-no-catalogs = no dialogue catalogues are configured; add [discovery].catalogs to recite.project.toml or pass --catalog
cli-help-command-catalog = Check and refresh dialogue PO catalogues against current source
cli-help-command-catalog-status = Report catalogue entries that are missing, untranslated or awaiting review
cli-help-command-catalog-refresh = Update dialogue PO catalogues from current source; changed source is marked for review
cli-help-arg-catalog-include = Dialogue PO catalogue to include in addition to [discovery].catalogs. Repeatable
cli-help-arg-catalog-check = Fail when any entry needs attention or any catalogue needs refreshing
cli-help-arg-catalog-format = Report as readable text or as deterministic JSON
cli-catalog-summary = {$catalog} ({$locale}): {$reviewed} reviewed, { $attention ->
        [one] {$attention} entry needs attention
       *[other] {$attention} entries need attention
    }
cli-catalog-no-locale = no Language header
cli-catalog-refresh-needed = {"  "}out of date with the source; run `recite catalog refresh`
cli-catalog-entry = {"  "}{$state}: `{$context}` at {$reference}
cli-catalog-state-missing = missing
cli-catalog-state-untranslated = untranslated
cli-catalog-state-needs-review = needs review
cli-catalog-state-source-changed = source changed
cli-catalog-refreshed = refreshed {$catalog}
cli-catalog-current = {$catalog} is already current
cli-help-command-coverage = Report which blocks, lines, choices and branch arms fixture runs reached
cli-help-arg-coverage-fixture = TOML fixture to run from the start block. Repeatable. Defaults to the project's [discovery].fixtures
cli-help-arg-coverage-require = TOML list of blocks, lines, choices and arms that must be visited; fail when any is not
cli-help-arg-coverage-max-steps = Stop a run after this many runtime operations, so a fixture that loops still reports what it reached
cli-help-arg-coverage-generate-missing = Write fixtures to reach what the existing ones miss, in the folder [discovery].fixtures selects from
cli-help-arg-coverage-format = Report as readable text or as deterministic JSON
cli-coverage-summary = {$asset} from { $fixtures ->
        [one] {$fixtures} fixture
       *[other] {$fixtures} fixtures
    }, starting at {$block}
cli-coverage-run-completed = {"  "}{$fixture}: completed in {$steps} steps
cli-coverage-run-stopped = {"  "}{$fixture}: stopped at the limit of {$limit} steps
cli-coverage-run-missing-condition = {"  "}{$fixture}: stopped; no [conditions] value for `{$query}`
cli-coverage-run-missing-choice = {"  "}{$fixture}: stopped; no [choices] entry for prompt {$prompt_keys}
cli-coverage-run-condition-values-used-up = {"  "}{$fixture}: stopped; condition `{$query}` was checked again, but [conditions] lists only { $listed ->
        [one] {$listed} value
       *[other] {$listed} values
    } for it
cli-coverage-run-choices-used-up = {"  "}{$fixture}: stopped; prompt `{$key}` was reached again, but [choices] lists only { $listed ->
        [one] {$listed} choice
       *[other] {$listed} choices
    } for it
cli-coverage-run-reply = {"  "}{$fixture}: {$reason}
cli-coverage-run-unacknowledged-effect = {"  "}{$fixture}: stopped at blocking effect `{$effect}`; set [effects] auto_ack_blocking to continue
cli-coverage-run-error = {"  "}{$fixture}: failed: {$message}
cli-coverage-partial = partial: not every run reached the end of the scene
cli-coverage-blocks = blocks: {$visited} of {$total} entered
cli-coverage-lines = lines: {$visited} of {$total} delivered
cli-coverage-choices = choices: {$visited} of {$total} selected, {$offered} more offered
cli-coverage-arms = branch arms: {$visited} of {$total} taken; arms are named by source location and move when the source above them changes
cli-coverage-unobserved-heading = not reached by these fixtures:
cli-coverage-unreachable-heading = can't be reached from {$block}, whatever the game's state:
cli-coverage-unentered-heading = can't be reached from any scene:
cli-coverage-unreachable-block = {"  "}block {$key} at {$location}, and everything in it
cli-coverage-item = {"  "}{$kind} {$key} at {$location}
cli-coverage-item-offered = {"  "}{$kind} {$key} at {$location}, offered but not selected
cli-coverage-kind-block = block
cli-coverage-kind-line = line
cli-coverage-kind-choice = choice
cli-coverage-kind-arm = arm
cli-coverage-unmet-heading = required but not visited:
cli-coverage-unmet = {"  "}{$kind} {$key}; extend {$fixtures}, which reached its block
cli-coverage-unmet-no-run = {"  "}{$kind} {$key}; no fixture reached its block
cli-coverage-unmet-unknown = {"  "}{$kind} {$key} is not in the compiled dialogue
cli-coverage-unmet-unreachable = {"  "}{$kind} {$key}; no fixture can reach it
cli-coverage-starter = wrote {$fixture} to reach {$kind} {$key}
cli-coverage-starter-stuck = no fixture for {$kind} {$key}: found no way through it to END
cli-coverage-starter-none = no fixtures to write: everything reachable already has a fixture
cli-help-command-report = Summarise dialogue changes since a git revision
cli-help-arg-report-since = Git revision to compare against, such as a pull request's base or the last release tag
cli-help-arg-report-format = Print readable text, Markdown for a pull request comment, or JSON
cli-report-heading = Dialogue changes since {$since}
cli-report-no-changes = No dialogue changed.
cli-report-lines = Lines: {$added} added, {$revised} revised, {$removed} removed
cli-report-choices = Choices: {$added} added, {$revised} revised, {$removed} removed
cli-report-removed-ids = Removed IDs: {$ids}. Translations and saves keyed on them no longer match.
cli-report-saves = Saved sessions: {$resumed} of {$total} save points still resume
cli-report-fallbacks = Saves in these blocks fall back: {$blocks}
cli-report-unreached = No fixture reaches: {$ids}
cli-report-arms = Branch arms the fixtures take: {$taken} of {$total}
cli-report-more = {$ids} and {$count} more
cli-report-no-fixtures = The project has no fixtures, so the report leaves out what fixtures reach.
cli-report-translations = Translations
cli-report-catalog = {$catalog}: {$count ->
    [one] {$count} entry
   *[other] {$count} entries
} to translate or review
cli-help-command-export = Write the dialogue as a script to read, or as a project for another tool
cli-help-arg-export-format = Print readable text, or one JSON record per line for editors and CI
cli-help-arg-export-to = Export target. Omit it in a terminal to choose from a list
cli-help-arg-export-output = Where to write: a .md or .html file for a script, or a new folder for a project. Without it, a script prints as Markdown and a project shows what would change
cli-help-arg-export-accept-partial = Write the project even though some things change or are left out, once you've reviewed them
cli-help-arg-export-game = Also write game code: unity for Ink or Yarn Spinner, typescript for Ink
cli-help-arg-script-locale = Dialogue locale to write in; omit it for the source language
cli-help-arg-script-scene = Only the blocks this scene can reach. Repeatable
cli-help-arg-script-block = Only this block. Repeatable
cli-help-command-stats = Count words per speaker and find the longest stretches without a choice
cli-help-arg-stats-pace = Words a minute for reading times; defaults to an average pace reading aloud
cli-help-arg-stats-longest = How many of the longest stretches to list
cli-help-arg-stats-format = Print readable text or JSON
cli-script-language = Language: {$locale}
cli-script-untranslated = untranslated
cli-script-if = If {$condition}
cli-script-otherwise = Otherwise
cli-script-case = If {$condition} is {$case}
cli-script-case-other = If {$condition} is anything else
cli-script-requires = needs {$condition}
cli-script-end = End
cli-script-effect = {$mode} effect {$call}
cli-export-written = wrote {$output}
cli-game-handlers = { $count ->
        [one] {$count} handler
       *[other] {$count} handlers
    } to finish in {$path}
cli-export-starts = scenes start at: {$starts}
cli-stats-total = {$words ->
    [one] {$words} word
   *[other] {$words} words
} in {$lines ->
    [one] {$lines} line or choice
   *[other] {$lines} lines and choices
}, about {$time} read aloud at {$pace} words a minute
cli-stats-speakers-heading = Speakers
cli-stats-speaker = {"  "}{$speaker}: {$words ->
    [one] {$words} word
   *[other] {$words} words
} in {$lines ->
    [one] {$lines} line
   *[other] {$lines} lines
}, about {$time}
cli-stats-no-speaker = no speaker
cli-stats-choices = {"  "}player choices: {$words ->
    [one] {$words} word
   *[other] {$words} words
} in {$count ->
    [one] {$count} choice
   *[other] {$count} choices
}
cli-stats-stretches-heading = Longest stretches without a choice
cli-stats-stretch = {"  "}{$first} to {$last}, from {$block}: {$lines ->
    [one] {$lines} line
   *[other] {$lines} lines
}, {$words ->
    [one] {$words} word
   *[other] {$words} words
}, about {$time}
cli-stats-no-stretches = {"  "}none: every conversation starts with a choice
cli-stats-minutes = {$minutes} min {$seconds} s
cli-stats-seconds = {$seconds} s
cli-error-block-unknown = the project has no block {$block}
cli-error-export-option = {$option} only works with --to {$target}
cli-error-export-target = Choose an export target with --to (ink, json, script, twee or yarn); for example, recite export --to yarn
cli-export-guide-target = What do you want to export to?
cli-error-export-output = can't tell what to write from {$output}; name it .md or .html
cli-help-command-recording = Report, export and import recording handoffs
cli-help-command-recording-status = Report which lines need recording, are recorded, or changed since they were recorded
cli-help-command-recording-export = Export a recording script for selected lines as CSV or JSON
cli-help-command-recording-import = Validate returned takes and record them in the recording sidecar
cli-help-arg-recording-locale = Dialogue locale to record; omit it for the source language
cli-help-arg-recording-check = Fail when any line needs recording, is stale or is obsolete
cli-help-arg-recording-block = Export only lines in this block. Repeatable
cli-help-arg-recording-state = Export lines in this state; defaults to to-record and stale. Repeatable
cli-help-arg-recording-handoff = Name recorded with each returned take
cli-help-arg-recording-format = Handoff file format
cli-help-arg-recording-output = Write the handoff here; without it nothing is written
cli-help-arg-recording-file = Returned handoff file
cli-help-arg-recording-apply = Update the recording sidecar; without it the import is only validated
cli-recording-source-language = source language
cli-recording-summary = {$language} · { $attention ->
        [one] {$attention} needs attention
       *[other] {$attention} need attention
    } · {$recorded} recorded · {$approved} approved · {$unvoiced} unvoiced · {$not_ready} not ready
cli-recording-entry = {"  "}{$reference}  {$state}  {$id}  {$block}
cli-recording-obsolete = {"  "}obsolete  `{$id}` is no longer in the source
cli-recording-state-to-record = to record
cli-recording-state-stale = stale
cli-recording-export-selected = { $count ->
        [one] {$count} item
       *[other] {$count} items
    } selected for {$language}
cli-recording-export-item = {"  "}`{$id}` ({$state})
cli-recording-export-preview = nothing written; pass --output to write the handoff
cli-recording-export-written = wrote {$output}
cli-recording-import-refused = row {$row}: `{$id}` {$reason}
cli-recording-reason-unknown-id = is not a line in the source
cli-recording-reason-wrong-locale = belongs to locale `{$found}`, not this import's
cli-recording-reason-duplicate-take = repeats take {$take}
cli-recording-reason-not-ready = has no reviewed translation to record
cli-recording-reason-stale = was handed off before the line changed; its current revision is {$current}
cli-recording-reason-missing-media = names take {$take}, which is not in the project
cli-recording-import-summary = {$added} new takes, {$present} already recorded
cli-recording-import-preview = nothing applied; pass --apply to update {$sidecar}
cli-recording-import-applied = updated {$sidecar}
cli-diagnostic-errors = { $count ->
        [one] { $count } error
       *[other] { $count } errors
    }
cli-diagnostic-warnings = { $count ->
        [one] { $count } warning
       *[other] { $count } warnings
    }
cli-diagnostic-notes = { $count ->
        [one] { $count } note
       *[other] { $count } notes
    }
cli-diagnostic-summary = { $problems } in { $files ->
        [one] { $files } file
       *[other] { $files } files
    }

watch-building = watching {$path} · Ctrl-C stops
watch-waiting-for-changes = waiting for changes
watch-rebuilding = rebuilding
watch-build-succeeded = { $count ->
        [one] built {$count} asset
       *[other] built {$count} assets
    }
watch-build-duration-microseconds = {$duration} µs
watch-build-duration-milliseconds = {$duration} ms
watch-build-failed-waiting = build failed; the last good asset is kept
watch-status-ok = ok
watch-status-error = error
watch-status-fixed = fixed
watch-build-failed = build failed: {$error}
watch-build-failed-partial = build {$status}: partial publication; failed target {$failed}; recovery targets: {$recovery}{$records}
watch-build-failed-indeterminate = build {$status}: publication state is indeterminate; recovery targets: {$recovery}{$records}
watch-build-failed-refused = build {$status}: publication refused: {$reason}{$records}
watch-build-failed-not-attempted = build {$status}: publication not attempted: {$reason}{$records}
watch-build-failed-published = build {$status}: publication unexpectedly reported success{$records}
watch-build-failed-unsupported = build {$status}: publication returned an unsupported outcome{$records}
watch-build-failed-partial-with-failure = build {$status}: partial publication; failed target {$failed}; recovery targets: {$recovery}; {$failure}{$records}
watch-build-failed-indeterminate-with-failure = build {$status}: publication state is indeterminate; recovery targets: {$recovery}; {$failure}{$records}
watch-build-failed-refused-with-failure = build {$status}: publication refused: {$reason}; {$failure}{$records}
watch-build-failed-not-attempted-with-failure = build {$status}: publication not attempted: {$reason}; {$failure}{$records}
watch-build-failed-published-with-failure = build {$status}: publication unexpectedly reported success; {$failure}{$records}
watch-build-failed-unsupported-with-failure = build {$status}: publication returned an unsupported outcome; {$failure}{$records}
watch-build-status-succeeded = succeeded
watch-build-status-failed = failed
watch-build-status-stale = stale
watch-build-status-cancelled = cancelled
watch-build-status-superseded = superseded
watch-build-status-unknown = unknown
watch-build-recovery-targets-empty = <none>
watch-build-recovery-targets-list = {$target}
watch-build-recovery-required = build published {$count} assets; recovery required{$records}
watch-build-recovery-notice = recovery required{$records}
watch-build-recovery-summary = { $count ->
    [0] {$items}
   *[other] ; recovery markers: {$items}
}
watch-build-recovery-record = {$marker}: {$reason}{$detail}
watch-build-recovery-reason-stage-cleanup = stage cleanup failed
watch-build-recovery-reason-publication-indeterminate = publication outcome is indeterminate
watch-build-recovery-reason-publication-uncommitted = publication did not commit this target
watch-build-recovery-reason-unknown = recovery reason unavailable
watch-build-recovery-detail-io = ; I/O cause: {$kind} ({$raw_os_error}) {$message}
watch-build-recovery-io-already-exists = already exists
watch-build-recovery-io-invalid-input = invalid input
watch-build-recovery-io-not-found = not found
watch-build-recovery-io-permission-denied = permission denied
watch-build-recovery-io-other = other I/O failure
watch-build-failure-check-request-mismatch = build check request mismatch
watch-build-failure-check-freshness-mismatch = build check freshness mismatch
watch-build-failure-check-unknown = build check failed for an unknown reason
watch-build-failure-diagnostics = engine returned diagnostics
watch-build-failure-unknown = build failed for an unknown reason
watch-build-failure-engine-invalid-output = engine failure: invalid output
watch-build-failure-engine-host = engine failure: host failure
watch-build-failure-engine-unknown = engine failure: unknown failure
watch-build-failure-duplicate-target = duplicate build target {$target}
watch-build-failure-preparation = could not prepare {$target}: {$reason}
watch-build-failure-reason-rejected = target was rejected
watch-build-failure-reason-storage = storage failure
watch-build-failure-reason-unknown = unknown preparation failure
watch-build-failure-invalid-published-partition = invalid published target partition
watch-build-failure-invalid-partial-partition = invalid partial target partition
watch-build-failure-invalid-recovery-target = invalid recovery target
watch-build-failure-invalid-not-committed = publication did not commit the prepared batch
watch-build-failure-invalid-unknown = publication returned an unknown invalid outcome
watch-build-failure-refusal-stale-build-generation = stale build generation
watch-build-failure-refusal-stale-snapshot-generation = stale snapshot generation
watch-build-failure-refusal-stale-fingerprints = stale build fingerprints
watch-build-failure-refusal-request-identity-mismatch = request identity mismatch
watch-build-failure-refusal-unknown = publication was refused for an unknown reason
watch-build-failure-not-attempted-build-failed = build failed
watch-build-failure-not-attempted-cancelled = build was cancelled
watch-build-failure-not-attempted-superseded = build was superseded
watch-build-failure-not-attempted-stale = build was stale
watch-build-failure-not-attempted-no-candidates = build produced no candidates
watch-build-failure-not-attempted-preparation-failed = build preparation failed
watch-build-failure-not-attempted-invalid-outcome = publication outcome was invalid
watch-build-failure-not-attempted-unknown = publication was not attempted for an unknown reason
watch-event-error = watcher event error: {$error}

play-tui-starting = starting recite play TUI; use --ui plain for line-oriented output

play-start = recite play  asset {$asset}  block {$block}
play-choice-prompt = 1-{$count} or a choice ID
play-condition-prompt = {$query}  [y/n]
play-enum-condition-prompt = {$query}  [enum variant]
play-enum-condition-variants-prompt = {$query}  [{$variants}]
play-enum-condition-open-prompt = {$query}  [{$variants}/…]
play-ack-prompt = Enter to acknowledge
play-choice-unavailable = (unavailable)
play-choice-unavailable-reason = (unavailable: {$reason})
play-invalid-input = invalid input: {$message}

play-error-enter-y-or-n = enter y or n
play-error-enter-enum-variant = enter an enum variant
play-error-unhandled-enum-variant = `{$variant}` is not handled here; enter one of {$variants}
play-error-press-enter-or-ack = press Enter or type ack
play-restart-prompt = r to play again, Enter or q to quit
play-error-restart-answer = type r to play again, or press Enter or q to quit
play-error-empty-choice = choice selection cannot be empty
play-error-choice-index-out-of-range = choice index {$index} is out of range; enter 1-{$count} or a choice ID
play-error-choice-id-invalid = invalid choice ID `{$id}`: {$error}
play-error-choice-id-unavailable = choice ID `{$id}` is not available here
play-error-choice-unavailable = choice `{$id}` is unavailable
play-error-choice-unavailable-reason = choice `{$id}` is unavailable: {$reason}
play-recorded = recorded {$fixture}
play-record-unfinished = {$fixture} wasn't written because the scene didn't reach END
run-effect = {$function}{$args}

run-label-effect = effect
run-label-condition = condition
run-label-choose = choose
run-label-end = end
run-label-deferred = deferred
run-end-text = end of the conversation
run-choice-unavailable = unavailable
run-effect-acknowledged = {$mode}, acknowledged
run-effect-mode = {$mode}
tui-ready = ready
tui-finished = finished
tui-command = command:
tui-command-with-value = command: :{$command}
tui-unknown-command = unknown command: :{$command}
tui-choice-input-prefix = choice id/index>
tui-choice-input = choice id/index> {$input}
tui-enum-variant-input = enum variant> {$input}
tui-condition-yes-row = yes
tui-condition-no-row = no
tui-condition-yes-shortcut-row = (y)es
tui-condition-no-shortcut-row = (n)o
tui-enum-condition-hint = Type an enum variant and press Enter.
tui-enum-condition-variants-hint = Type one of {$variants} and press Enter.
tui-enum-condition-open-hint = Type {$variants} or any other variant and press Enter.
tui-ack-enter-hint = Press Enter to acknowledge

tui-header-title = recite play
tui-header-asset = asset
tui-header-block = block
tui-waiting = Waiting for the next runtime event...
tui-input-enum-variant = variant
tui-input-ack = ack
tui-input-choice = choice
tui-choice-unavailable = (unavailable)
tui-choice-unavailable-reason = (unavailable: {$reason})
tui-deferred-queue-title = Deferred Queue
tui-deferred-queue-scheduled = scheduled
tui-deferred-queue-ready-at-end = ready at end

tui-transcript-line = line
tui-transcript-prompt = prompt
tui-transcript-choice = choice
tui-transcript-condition = condition
tui-transcript-effect = effect
tui-transcript-ack = ack
tui-transcript-deferred = deferred
tui-transcript-end = end
tui-transcript-completed = acknowledged
tui-transcript-deferred-effects = deferred effects
tui-transcript-effect-text = {$function}{$args} · {$mode}
tui-transcript-deferred-effect-text = {$function}{$args}

tui-help-title = Help
tui-help-key-heading = Key
tui-help-action-heading = Action
tui-help-description-heading = Description
tui-help-action-close = close
tui-help-action-quit = quit
tui-help-action-restart = play again
tui-help-action-move = move
tui-help-action-submit = submit
tui-help-action-input = type
tui-help-action-shortcut = shortcut
tui-help-action-command = command
tui-help-action-help = help
tui-help-action-queue = queue
tui-help-description-close = close this help overlay
tui-help-description-open-help = open this help overlay
tui-help-description-quit = quit the current play session
tui-help-description-interrupt = interrupt the current play session
tui-help-description-move-choice = move the highlighted choice
tui-help-description-submit-choice = select the highlighted choice or the typed ID or number
tui-help-description-input-choice = type a choice ID or index
tui-help-description-move-condition = move between yes and no
tui-help-description-shortcut-condition = submit yes or no
tui-help-description-submit-condition = submit the highlighted condition value
tui-help-description-input-enum-condition = type the enum variant returned by this condition
tui-help-description-submit-enum-condition = submit the typed enum variant
tui-help-description-submit-effect = acknowledge the blocking effect
tui-help-description-finished = leave the finished play screen
tui-help-description-restart = play the scene again from the block it started at
tui-help-description-command = enter command mode
tui-help-description-queue = expand or collapse deferred effect queue
tui-footer-command = Enter runs command · Esc cancels

cli-error-play-eof = reached EOF while reading {$field}
cli-error-play-invalid-input = invalid play input: {$message}
cli-error-play-interrupted = play interrupted
cli-error-play-tui-requires-terminal = recite play --ui tui requires interactive stdin and stdout; use --ui plain for pipes, CI, or accessibility tools
cli-error-ui-config-read = failed to read UI config {$path}: {$source}
cli-error-ui-config-toml = failed to parse UI config {$path}: {$source}
cli-error-ui-locale-invalid = failed to parse UI config {$path}: invalid [ui].locale `{$locale}`; expected a BCP-47 locale such as "en-US" or "system"
cli-error-dialogue-catalog-conflict = dialogue catalog {$path} has conflicting translations for locale `{$locale}`, context `{$context}`, source text `{$source_text}`
cli-error-dialogue-catalog-plural-forms-conflict = dialogue catalog {$path} has conflicting Plural-Forms headers for locale `{$locale}` (existing `{$existing}`, provided `{$provided}`)
cli-error-dialogue-catalog-malformed = failed to parse dialogue catalog {$path} at line {$line}: {$reason}
cli-error-dialogue-catalog-missing-locale = dialogue catalogs require a dialogue locale; pass --locale for play or set [dialogue].locale in the fixture
cli-error-dialogue-catalog-spec-invalid = invalid dialogue catalog `{$spec}`; expected LOCALE=PATH
cli-error-dialogue-locale-invalid = invalid dialogue locale in {$field}: `{$locale}`; expected a BCP-47 locale such as "en-US"
cli-error-generic = {$message}
cli-error-diagnostic-rendering = failed to render diagnostic: {$source}
cli-error-diagnostic-code-malformed = malformed diagnostic code `{$code}`: expected an uppercase namespaced code such as RECITE_PARSE001{ $has_suggestion ->
    [true] ; did you mean `{$suggestion}`?
   *[false] {$suggestion}
}
cli-error-diagnostic-code-unknown = unknown diagnostic code `{$code}`{ $has_suggestion ->
    [true] ; did you mean `{$suggestion}`?
   *[false] {$suggestion}
}
cli-error-ui-catalog = failed to load UI text catalog: {$source}
cli-error-bench = {$message}
cli-error-benchmark = {$message}
cli-error-dialogue-catalog-reason-expected-directive = expected msgctxt, msgid, or msgstr
cli-error-dialogue-catalog-reason-expected-quoted-string = expected quoted gettext string
cli-error-dialogue-catalog-reason-missing-context = entry is missing msgctxt
cli-error-dialogue-catalog-reason-missing-id = entry is missing msgid
cli-error-dialogue-catalog-reason-missing-translation = entry is missing msgstr
cli-error-dialogue-catalog-reason-invalid-header = invalid PO header: {$detail}
cli-error-dialogue-catalog-reason-invalid-plural-rule = invalid PO Plural-Forms rule: {$detail}
cli-error-dialogue-catalog-reason-invalid-stable-id = invalid stable PO context `{$value}`
cli-error-dialogue-catalog-reason-duplicate-field = duplicate PO field {$field}
cli-error-dialogue-catalog-reason-duplicate-entry = duplicate PO catalogue entry `{$key}`
cli-error-dialogue-catalog-reason-invalid-field-order = {$detail}
cli-error-dialogue-catalog-reason-placeholder-mismatch = {$detail}
cli-error-dialogue-catalog-reason-plural-entries-unsupported = plural entries are not supported
cli-error-dialogue-catalog-reason-quoted-continuation-without-field = quoted continuation without msgctxt, msgid, or msgstr
cli-error-dialogue-catalog-reason-unexpected-text-after-quoted-string = unexpected text after quoted string
cli-error-dialogue-catalog-reason-unterminated-quoted-string = unterminated quoted string
cli-error-dialogue-catalog-reason-unsupported-escape = unsupported escape {$escape}
cli-error-decode-asset = failed to decode compiled asset {$path}: {$source}
cli-error-asset-metadata = failed to inspect compiled asset {$path}: {$source}
cli-error-asset-not-file = compiled asset path {$path} is not a regular file
cli-error-malformed-compiled-asset = malformed compiled asset: {$reason}
cli-error-diagnostics = diagnostics reported
cli-error-fixture-choice-index = fixture choice index {$index} is out of range for prompt {$prompt_keys} with {$choice_count} choices; indexes are 1-based
cli-error-fixture-choice-not-in-prompt = fixture choice `{$choice}` is not in prompt {$prompt_keys}
cli-error-ambiguous-fixture-choice = fixture block choice `{$block}` is ambiguous across {$prompt_count} prompts; use a line ID
cli-error-fixture-toml = failed to parse fixture {$path}: {$source}
cli-error-missing-path = input path does not exist: {$path}
cli-error-stable-id-baseline = cannot read stable IDs at `{$reference}`: {$detail}
cli-error-stable-id-reserved = stable ID `{$id}` contains `{$character}`, which is reserved and never appears in an ID
cli-error-stable-id-malformed = stable ID `{$id}` is malformed; use lowercase ASCII letters, digits, `_`, `.` and `-`, starting with a letter or `_`
cli-error-stable-id-in-use = stable ID `@{$id}` is already used by a line or choice
cli-error-stable-id-in-catalog = stable ID `@{$id}` still keys entries in catalogue {$catalog}; remove or rename those entries first
cli-error-stable-id-unknown = no line or choice carries stable ID `@{$id}`
cli-error-stable-id-ambiguous = stable ID `@{$id}` is carried by more than one header; select one as PATH:LINE
cli-error-stable-id-target = no stable ID header at {$target}
cli-error-stable-id-unchanged = stable ID `@{$id}` already has that name
cli-help-command-block = Rename blocks, the beats a scene is made of
cli-help-command-block-rename = Rename a block and every divert that reaches it, as an editor rename does
cli-help-arg-block-target = Block to rename, or FILE::BLOCK when several files define one by that name
cli-help-arg-new-block-name = New block name
cli-block-renamed = renamed block `{$from}` to `{$to}` in { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
cli-error-block-rename-unknown = no file defines block `{$block}`
cli-error-block-rename-ambiguous = block `{$block}` is defined in {$files}; pick one as FILE::{$block}
cli-error-block-rename-taken = {$file} already has a block named `{$block}`
cli-error-block-rename-invalid = `{$name}` is not a valid block name
cli-error-block-rename-unchanged = block `{$block}` already has that name
cli-error-block-rename-shared = more than one file defines block `{$block}`, and {$files} name it without saying which; rename it there by hand
cli-error-stable-id-catalog-malformed = catalogue {$catalog} is not valid PO; fix it before renaming IDs
cli-help-command-upgrade = Upgrade the current project or a folder of compiled assets
cli-help-arg-upgrade-input = Validate or convert only this .recitec file
cli-help-arg-upgrade-output = Write the explicit input file to a different file in an existing directory
cli-help-arg-upgrade-asset-dry-run = Plan and validate the upgrade without writing files
cli-asset-upgrade-unchanged = Already current {$path}
cli-asset-upgrade-planned = Would write flat asset {$path}
cli-asset-upgrade-written = Wrote flat asset {$path}
cli-asset-upgrade-missing = No compiled asset at {$path}. Run recite compile separately to build it.
cli-asset-upgrade-no-changes = No upgrade changes needed.
cli-asset-upgrade-no-candidates = No Recite project or .recitec files found in this folder.
cli-asset-upgrade-compile-separately = Run recite compile separately when ready to build the changed project sources. Converted assets keep their original save identity.
cli-asset-upgrade-partial = Some changes were already applied. Resolve the reported error and run recite upgrade again.
cli-asset-upgrade-outside-project = {$path} is outside the project folder. Use recite upgrade FILE.recitec to convert it explicitly.
cli-asset-upgrade-size = {$path} exceeds the compiled asset size limit for this platform or format. Split the source project into smaller assets if available.
cli-asset-upgrade-not-regular = {$path} must be a regular file. Symbolic links are unsupported.
cli-asset-upgrade-changed = {$path} changed during the upgrade. Run the command again with a stable input.
cli-asset-upgrade-conflict = {$path} already exists with different bytes. Choose another output file.
cli-asset-upgrade-protected = Cannot safely replace {$path} in place. Check its ownership, group, and write access or use --output to write a copy.
cli-asset-upgrade-replace = Could not replace {$path} ({$reason}). Check its access controls or use --output to write a copy.
cli-asset-upgrade-interrupted = Replacement of {$path} was interrupted ({$reason}). Recover the original from {$original}. The converted asset is in {$new}.
cli-asset-upgrade-interrupted-missing = Replacement of {$path} was interrupted ({$reason}). Recover the original from your backup if needed. The converted asset is in {$new}.
cli-asset-upgrade-identity-mismatch = The conversion of {$path} changed its save identity. The asset was not written.
cli-asset-upgrade-unsupported = {$path} has an unsupported compiled asset format. Use a Recite build compatible with that asset.
cli-asset-upgrade-expansion = Canonical string expansion in {$path} exceeds its {$limit}-byte allowance. Obtain an intact compiled asset.
cli-asset-upgrade-flat = Could not validate or encode flat asset {$path} ({$reason})
cli-asset-upgrade-legacy = Could not decode legacy asset {$path} ({$reason})
cli-asset-upgrade-identity = Could not verify the save identity of {$path} ({$reason})

cli-help-command-project-upgrade = Rewrite a project and its Rust code for Recite's breaking changes
cli-help-arg-upgrade-schema-source = Standalone TOML file the project's schema is exported from; the upgrade adds the declarations it needs there
cli-help-arg-upgrade-dry-run = List the changes without writing them
cli-upgrade-moved = moved { $count ->
        [one] { $count } line or choice
       *[other] { $count } lines and choices
    } to the game's inputs
cli-upgrade-would-move = would move { $count ->
        [one] { $count } line or choice
       *[other] { $count } lines and choices
    } to the game's inputs
cli-upgrade-named = named the arguments of { $count ->
        [one] { $count } condition or effect
       *[other] { $count } conditions and effects
    }
cli-upgrade-would-name = would name the arguments of { $count ->
        [one] { $count } condition or effect
       *[other] { $count } conditions and effects
    }
cli-upgrade-nothing = nothing to upgrade; the project is current
cli-upgrade-declared = declared input `{$name}` as {$type} in {$schema}
cli-upgrade-would-declare = would declare input `{$name}` as {$type} in {$schema}
cli-upgrade-disagreement = `{$name}` was bound as {$types}; check that {$type} is right
cli-upgrade-held-undeclared = {$location} keeps `bind=` until the schema declares {$inputs}
cli-upgrade-held-plural = {$location} keeps `bind=`: its count reads `{$input}`, which the schema declares as {$type}, not int
cli-upgrade-declare-hint = declare these inputs where the schema is made and run the upgrade again, or pass --schema-source with the TOML it is exported from
cli-error-schema-source-mismatch = {$source} is not the source of the project's schema; export it with `recite schema export` first
cli-upgrade-held-metadata = {$location} keeps `bind=` because the game already uses `plural` as metadata
cli-upgrade-held-count = {$location} keeps `bind=`: on a plural line `{"{count}"}` can only show the line's count, and `{$placeholder}` shows the game's `count`
cli-upgrade-would-change = would change {$file}
cli-upgrade-changed = changed {$file}
cli-upgrade-fixture-scene-ambiguous = {$fixture} could run in more than one scene ({$scenes}); add `scene` under `[dialogue]` to choose one
cli-upgrade-fixture-scene-none = {$fixture} reaches a prompt with no matching choice in every scene; add `scene` under `[dialogue]` to set its scene
cli-upgrade-fixture-scene-unchecked = Skipped {$fixture} because the dialogue has errors; fix them and run `recite project upgrade` again
cli-upgrade-fixture-unreadable = Skipped {$fixture} because it cannot be read: {$reason}
cli-upgrade-fixture-choices-keyed = {$fixture} still uses the old [choices] table because it doesn't play to END: {$reason}. Run `recite play --record {$fixture}` to finish it
cli-upgrade-fixture-choices-no-scene = {$fixture} still uses the old [choices] table because recite.project.toml has no scene to play it in
cli-upgrade-fixture-loops = still going after {$steps} steps
cli-upgrade-invalid = the upgrade would leave these errors in the rewritten files, so nothing was written; this is a fault in Recite, so please report it
cli-error-schema-source-unneeded = the project names no schema, so its lines need no declarations; leave out --schema-source {$source}
cli-error-catalog-malformed = catalogue {$catalog} is not valid PO: {$detail}
cli-error-catalog-refresh = cannot refresh catalogue {$catalog}: {$detail}
cli-error-catalog-changed = catalogue {$catalog} changed during the refresh; run the refresh again
cli-error-coverage-requirements = failed to parse coverage requirements {$path}: {$source}
cli-error-catalog-locale = no catalogue declares Language `{$locale}`; add one to [discovery].catalogs
cli-error-recording-sidecar = recording sidecar {$sidecar} is invalid: {$detail}
cli-error-recording-handoff = handoff {$file} is invalid: {$detail}
cli-error-fixture-condition-values-used-up = condition `{$query}` was checked again, but the fixture's [conditions] lists only { $listed ->
        [one] {$listed} value
       *[other] {$listed} values
    } for it
cli-error-fixture-choices-used-up = prompt `{$key}` was reached again, but the fixture's [choices] lists only { $listed ->
        [one] {$listed} choice
       *[other] {$listed} choices
    } for it
cli-fixture-reply-not-offered = at {$at} the next reply should be one of {$choices}; the fixture lists `{$reply}`, which belongs to the prompt at {$offered_at}
cli-fixture-reply-unknown = at {$at} the next reply should be one of {$choices}; the fixture lists `{$reply}`, which the dialogue doesn't have
cli-fixture-reply-unavailable = at {$at} the fixture lists `{$reply}`, which isn't available on this visit
cli-fixture-replies-ended = at {$at} the next reply should be one of {$choices}, but the fixture lists no more
cli-fixture-replies-used-up = at {$at} the next reply should be one of {$choices}; the prompt was reached again, but the fixture lists only { $listed ->
        [one] {$listed} reply
       *[other] {$listed} replies
    } for it
cli-fixture-replies-left-over = the scene ended before the fixture used {$replies}
cli-fixture-replies-dropped = {$fixture} lists {$replies}, which the scene never reaches, so the new list leaves them out
cli-fixture-record-hint = `recite play --record {$fixture}` plays what it can, asks you for the rest and saves the fixture
cli-error-missing-fixture-choice = fixture has no choice for this prompt; add a [choices] entry keyed by {$prompt_keys}, whose value is the ID of the choice to take
cli-help-command-save = Players' saved sessions across dialogue patches
cli-help-command-save-impact = Show where players' saves resume after a dialogue patch, and which fall back
cli-help-command-save-inspect = Show what a saved session holds without the game, and how it restores against an asset
cli-help-arg-save-candidate = Patched compiled asset, or project root to build
cli-help-arg-save-baseline = Compiled asset players' saves were taken against
cli-help-arg-save-since = Git revision, such as the last release tag, whose project build players' saves were taken against (default: [saves] baseline in recite.project.toml)
cli-help-arg-save-check = Fail when a save point falls back outside an --allow-fallback block
cli-help-arg-allow-fallback = Block whose save points may fall back; repeat for each block
cli-help-arg-save-format = Write a text report or a JSON document
cli-help-arg-save-file = Saved session bytes, as the game stored them
cli-help-arg-save-asset = Compiled asset to predict the restore outcome against
cli-save-impact-identical = {$asset}: unchanged; { $total ->
        [one] its {$total} save point restores exactly
       *[other] all {$total} save points restore exactly
    }
cli-save-impact-summary = {$asset}: { $total ->
        [one] {$total} save point
       *[other] {$total} save points
    }: {$exact} exact, {$unchanged} in unchanged blocks, {$text} with edited text, {$relocated} relocated, { $fallback ->
        [one] {$fallback} falls back
       *[other] {$fallback} fall back
    }
cli-save-impact-prompts = { $count ->
        [one] {$count} pending prompt is evaluated again from the patched content
       *[other] {$count} pending prompts are evaluated again from the patched content
    }
cli-save-impact-fallback = {$location}: a save {$point} in block `{$block}` falls back: {$reason}
cli-save-impact-acknowledged = acknowledged with --allow-fallback {$block}
cli-save-impact-unacknowledged = { $count ->
        [one] {$count} save point falls back
       *[other] {$count} save points fall back
    }; keep their stable IDs and the effects around them, or acknowledge the blocks with --allow-fallback BLOCK
cli-save-point-block-start = at the start
cli-save-point-after-line = after line @{$line}
cli-save-point-prompt = at prompt {$prompt}
cli-save-point-blocking-effect = waiting for blocking effect `{$function}`
cli-save-point-after-effect = after effect `{$function}`
cli-save-reason-block-removed = the block was removed or renamed
cli-save-reason-landmark-removed = {$landmark} no longer exists as the line or prompt it was
cli-save-reason-landmark-moved = {$landmark} moved to another block or branch
cli-save-reason-landmark-ambiguous = the choices of {$landmark} now belong to more than one prompt
cli-save-reason-statements-changed = a statement between {$landmark} and the save point was added, removed or edited
cli-save-reason-statements-changed-start = a statement between the start of the block and the save point was added, removed or edited
cli-save-reason-branch-removed = the `if` or `match` branch it was inside no longer exists
cli-save-reason-level-refused = it needs `{$required}` but the host allows at most `{$allowed}`
cli-save-inspect-summary = {$asset}: saved in block `{$block}` {$position} (snapshot format {$format}, compiler {$compiler})
cli-save-inspect-position-start = before its first line
cli-save-inspect-position-after = after {$landmark}
cli-save-inspect-position-ended = at its end
cli-save-inspect-pending-prompt = waiting at a prompt with choices {$choices}
cli-save-inspect-pending-effect = waiting for blocking effect `{$function}` ({$id})
cli-save-inspect-deferred = deferred effects the game still receives: {$functions}
cli-save-inspect-ended = the conversation had ended
cli-save-inspect-resumes = Against {$asset}: resumes ({$level})
cli-save-inspect-reevaluated = the pending prompt is evaluated again from the patched content
cli-save-inspect-fallback = Against {$asset}: falls back: {$reason}
cli-save-baseline-diagnostics = these diagnostics are from the project at `{$reference}`; to compare against what you shipped, give the shipped compiled asset as the baseline instead
cli-save-inspect-restores-nothing = Against {$asset}: restores no session, because the conversation had ended
cli-error-save-baseline = cannot build the project at `{$reference}`: {$detail}
cli-error-save-since-needs-project = --since compares project builds; {$candidate} is not a project directory
cli-error-save-no-baseline = no baseline for {$candidate}: pass --baseline or --since, or set `baseline` under [saves] in recite.project.toml
cli-error-save-missing-asset = the candidate builds no asset `{$asset}`; compare assets with the same asset ID
cli-error-save-build = the project build failed: {$detail}
cli-error-save-snapshot = {$path} is not a readable Recite save: {$detail}
cli-help-arg-watch-save-baseline = After each build, report where saves from this git revision or compiled asset resume (readable output only; default: [saves] baseline in recite.project.toml)
cli-error-no-inputs = no .recite inputs found
cli-error-format-unsafe = left {$path} unchanged: formatting it would have changed more than its layout. This is a bug in `recite fmt`
cli-error-no-inputs-outside-project = no paths given and no recite.project.toml found here or above; pass the .recite files or directories to read
cli-error-schema-required = --only metadata needs a schema: pass --schema, or declare [project].schema in recite.project.toml
cli-error-block-required = pass --block: no scene in recite.project.toml uses {$asset}
cli-error-output-required = pass --output: compiling outside a project, or given sources or --schema, writes one asset where you say
cli-error-structured-output-required = pass --output with --format structured, which reports one asset; for a project's assets, run recite watch --format structured
cli-error-fixtures-required = pass --fixture, or select fixtures with [discovery].fixtures in recite.project.toml
cli-error-asset-required = pass a compiled asset: there is no recite.project.toml here, or it declares no scenes
cli-error-scene-ambiguous = pass one scene's compiled asset: recite.project.toml has scenes in {$assets}
cli-error-fixture-ambiguous = pass --fixture: [discovery].fixtures in recite.project.toml selects {$fixtures}
cli-error-coverage-scene-required = pass one scene's compiled asset: --block and --format json report a single scene, and recite.project.toml declares several
cli-error-coverage-fixtures-required = no fixtures to run: pass --fixture, select some with [discovery].fixtures in recite.project.toml, or generate some with --generate-missing
cli-error-coverage-fixture-pattern = [discovery].fixtures in recite.project.toml doesn't select {$fixture}, so the project would never run it; add a pattern that does
cli-help-arg-coverage-asset = Compiled .recitec asset to report; defaults to every scene's asset in recite.project.toml
cli-error-block-unused = pass --block: no scene in recite.project.toml uses {$asset}; its scenes use {$used}
cli-error-scene-unknown = recite.project.toml has no scene {$scene}; its scenes are {$scenes}
cli-error-fixture-scene-unknown = {$fixture} names scene {$scene}, which recite.project.toml doesn't declare; its scenes are {$scenes}
cli-error-record-other-scene = {$fixture} is for scene {$scene}, which doesn't start at block {$block}; record to another fixture or play without --block
cli-error-play-source = {$path} is dialogue source; play its project folder, or compile it to a .recitec first
cli-error-no-scenes = recite.project.toml declares no scenes to play; pass a compiled asset and --block
cli-error-scene-needs-project = --scene picks a project scene; pass the project folder rather than a compiled asset
cli-error-block-ambiguous = pass --block: scenes in recite.project.toml start {$asset} at {$blocks}
cli-error-schema-fresh-pair = pass both --expected and --actual, or neither to check the project here
cli-error-schema-fresh-no-schema = recite.project.toml declares no [project].schema to check
cli-error-schema-fresh-no-producer = no recite.producer.toml registers a schema producer here; pass --expected and --actual to compare two exports
cli-error-schema-producer = the schema producer could not export a schema: {$detail}
cli-warning-schema-differs = warning: --schema {$given} is not the project schema {$declared}; checking against {$given}
cli-warning-fixture-scene-unnamed = warning: {$fixture} names no scene and runs from every scene's start block; add `scene` under `[dialogue]` or run `recite project upgrade` before it becomes required in 0.4.0
cli-warning-fixture-choices-keyed = warning: {$fixture} uses the old [choices] table, which 0.4.0 removes; run `recite project upgrade` to list its choices in play order under `[dialogue]`
cli-error-output-overwrites-input = refusing to overwrite input {$input} with output {$output}
cli-error-blocking-effect = blocking effect `{$effect}` requires [effects].auto_ack_blocking = true in the fixture
cli-error-bench-json = failed to read or write benchmark JSON: {$error}
cli-error-trace-json = failed to encode trace JSON: {$error}
cli-error-schema-inspection-json = failed to encode schema inspection JSON: {$error}
cli-error-schema-inspection-unsupported-format = unsupported schema inspection format `{$format}` for {$path}
cli-error-schema-inspection-malformed = malformed {$format} schema input {$path}
cli-error-schema-inspection-invalid-summary = invalid schema inspection summary: {$reason}
cli-schema-bindings-written = Wrote {$path}
cli-schema-bindings-current = {$path} is up to date
cli-error-schema-bindings-clash = {$first} and {$second} are both called `{$name}` in code; rename one or give it a `code_name`
cli-error-schema-bindings-no-name = {$item} has no letters or digits to name it by
cli-error-schema-bindings-letter = {$item} needs a `code_name`, because C# names can't contain `{$letter}`
cli-error-schema-bindings-array = {$item} is an array, which dialogue can't pass
cli-error-schema-bindings-namespace = `{$namespace}` isn't a C# namespace
cli-error-schema-bindings-path = bindings path `{$path}` has to be a .{$extension} file inside the project
cli-error-schema-bindings-no-schema = recite.project.toml declares no [project].schema to write types for
cli-error-schema-bindings-no-settings = recite.project.toml doesn't say where to write; set path under [bindings.unity], [bindings.godot] or [bindings.typescript]
cli-error-unknown-prompt = runtime emitted an unknown prompt line={$line} choices=[{$choices}]
cli-error-read = failed to read {$path}: {$source}
cli-error-read-dir = failed to read directory {$path}: {$source}
cli-error-write = failed to write {$path}: {$source}
cli-error-write-unrestored = failed to write {$path}: {$source}; these files couldn't be put back, so restore them by hand: {$backups}
cli-error-watch = {$message}

lsp-rename-id-reserved = Stable ID `{$id}` contains `{$character}`, which is reserved and never appears in an ID.
lsp-rename-id-malformed = Stable ID `{$id}` is malformed. Use lowercase ASCII letters, digits, `_`, `.` and `-`, starting with a letter or `_`.
lsp-rename-id-in-use = Stable ID `@{$id}` is already used by a line or choice.
lsp-rename-id-in-catalog = Stable ID `@{$id}` still keys entries in catalogue {$catalog}. Remove or rename those entries first.
lsp-rename-id-catalog-malformed = Catalogue {$catalog} is not valid PO. Fix it before renaming stable IDs.
lsp-rename-id-catalog-unreadable = Catalogue {$catalog} cannot be read, so stable IDs cannot be renamed safely.
lsp-rename-id-fixture-unreadable = One of the project's fixtures cannot be read, so stable IDs cannot be renamed safely.
lsp-rename-id-incomplete = Stable IDs can be renamed only when the whole project and all of its catalogues are available.
lsp-rename-block-shared = Can't rename `{$block}`: more than one file defines a block with that name, and Recite can't tell which one is used in {$files}.
lsp-rename-block-taken = Can't rename the block to `{$block}`: {$file} already lists a choice under that name.
lsp-rename-block-unreadable = Can't rename the block: Recite couldn't read `recite.project.toml` or one of the fixtures.
lsp-format-manifest-unreadable = Can't format this document: { $error }
lsp-format-unsafe = Can't format this document: the result would change more than whitespace. This is a bug in Recite.
lsp-inlay-incoming-links = { $count ->
        [one] ← { $count } incoming link
       *[other] ← { $count } incoming links
    }
lsp-hover-requires = requires=(...) keeps the choice visible and marks it unavailable when the condition is false.
lsp-hover-if = :if structurally omits hidden dialogue content when the condition is false.
lsp-hover-speaker = Recite speaker `{$name}`.
lsp-hover-speaker-with-display-name = Recite speaker `{$name}` ({$display_name}).
lsp-hover-metadata = Recite metadata key `{$name}`.{$detail}
lsp-hover-metadata-with-domain = Recite metadata key `{$name}`. Values use metadata domain `{$domain}`.{$detail}
lsp-hover-condition = condition -> {$returns}
lsp-hover-effect = effect request -> {$modes}
lsp-hover-input = input `{$name}` -> {$type}
lsp-hover-projection-query = projection query `{$name}` -> {$returns}
lsp-hover-presentation-projector = presentation projector `{$name}` with {$inputs} inputs, {$queries} queries, and {$outputs} outputs.
lsp-hover-presentation-output = presentation output `{$name}` from projector `{$projector}` -> {$target} {$kind}.
lsp-hover-presentation-label = presentation label `{$name}` with {$count} placeholder bindings.
lsp-hover-block = Recite block `{$name}` in the current project index.
lsp-hover-fixture-choice = "{$text}", in block `{$block}` of {$file}.
lsp-hover-fixture-reply = "{$text}", answering "{$line}" in block `{$block}` of {$file}.
lsp-hover-registry = Recite registry `{$name}`.{$detail}
lsp-hover-metadata-domain = Recite metadata domain `{$name}`.{$detail}
lsp-hover-availability-reason = Availability reason '{$name}'.{$detail}
lsp-hover-registry-value = Registry value '{$word}' in '{$name}'.{$detail}
lsp-hover-enum-value = Enum value '{$word}' in '{$name}'.
lsp-hover-domain-value = Metadata domain value '{$word}' in '{$name}'{$context}.{$detail}
lsp-hover-produced-by =  Produced by {$kind} `{$id}`{$label}.
lsp-hover-schema-producer =  Schema producer {$kind} '{$id}'.
lsp-hover-schema-freshness =  Content fingerprint { $fingerprint_state ->
    [present] {$fingerprint}
   *[absent] none {$fingerprint}
}; {$inputs} producer input fingerprints{$scope}.
lsp-hover-schema-freshness-state =  Freshness { $state ->
    [fresh] fresh
    [stale] stale
   *[other] unavailable
}: content { $content ->
    [fresh] fresh
    [stale] stale
   *[other] unavailable
}; manifest { $manifest ->
    [fresh] fresh
    [stale] stale
   *[other] unavailable
}; registries {$registries}; metadata domains {$metadata_domains}.
lsp-hover-schema-freshness-unavailable =  Freshness unavailable: { $reason ->
    [no-comparison-snapshot] no comparison snapshot
    [no-producer-metadata] no producer metadata
   *[other] unavailable for this client
}.
lsp-hover-schema-freshness-status = { $status ->
    [fresh] fresh
    [stale] stale
    [absent] none
   *[other] unavailable
}
lsp-hover-schema-scoped-fingerprints =  (scoped: {$fingerprints})
lsp-completion-availability-reason = parameterless availability reason
lsp-completion-block = Recite block
lsp-completion-speaker = Recite speaker
lsp-completion-metadata-key = Recite metadata key
lsp-completion-metadata-key-with-domain = Recite metadata key -> {$domain}
lsp-completion-metadata-domain = metadata domain `{$domain}`
lsp-completion-condition = condition -> {$returns}
lsp-completion-condition-documentation = Recite condition function
lsp-completion-effect = effect request -> {$modes}
lsp-completion-effect-documentation = Recite effect request
lsp-completion-projection-query = projection query call -> {$function}
lsp-completion-projection-query-documentation = Schema-owned presentation projection query function
lsp-completion-projection-query-function = projection query -> {$returns}
lsp-completion-projection-query-call = projection query call -> {$function}
lsp-completion-projection-input = projection input -> {$type}
lsp-completion-projector = presentation projector
lsp-completion-output = presentation output -> {$kind}
lsp-completion-label = presentation label template
lsp-completion-input = input -> {$type}
lsp-completion-input-documentation = Value the game supplies
lsp-completion-markup = markup tag
lsp-code-action-insert-missing-id = Insert missing stable ID
lsp-code-action-insert-all-missing-ids = Insert all missing stable IDs in file
lsp-code-action-create-block-stub = Create block stub `{$block}`
lsp-code-action-move-header-prose = Move the text to the next line
lsp-code-action-apply-suggestion = Change to `{$suggestion}`
lsp-code-action-add-condition = Add condition `{$name}` to schema
lsp-code-action-add-effect = Add effect `{$name}` to schema
lsp-code-action-schema-action = Schema capability ({ $declaration_kind ->
    [type] type
    [registry] registry
    [speaker] speaker
    [condition] condition
    [reason] reason
    [effect] effect
    [metadata-domain] metadata domain
    [metadata] metadata
    [projection-query] projection query
    [projector] projector
    [markup] markup
   *[schema] schema
}{$declaration_name}): { $action ->
    [open-source] open source declaration
    [edit-standalone] edit standalone source
    [invoke] invoke producer
    [retry] retry producer failure
    [read-only] read-only generated schema
    [unavailable] unavailable schema action
   *[other] schema action
} ({ $producer_state ->
    [present] {$producer}
   *[absent] no producer{$producer}
})
lsp-code-action-schema-disabled = Schema capability unavailable: { $reason ->
    [source-location] source location is not available
    [standalone-source-closed] standalone source is not open with a version
    [standalone-edit] standalone source edit is not available
    [producer-contract] producer execution contract is not available
    [generated-read-only] generated schema is read-only
    [unknown-source-owner] source owner is unknown
    [producer-capability] producer capability is unavailable
   *[other] schema action is not supported by this client
}.
lsp-code-action-prose-replace = Replace with “{$replacement}”
lsp-code-action-prose-add-word = Add “{$word}” to the project dictionary
lsp-warning-ui-config = UI configuration could not be loaded (code {$code}): {$detail}; using embedded en-US UI text.
lsp-client-start-failed = Recite language server could not be started: {$detail}.
lsp-client-error = Recite language server error: {$detail}.
lsp-client-exited = Recite language server exited.
lsp-client-restart-scheduled = Recite language server restart scheduled in {$milliseconds} milliseconds.
lsp-client-restart-exhausted = Recite language server restart attempts exhausted.
lsp-client-transport-failed = Recite language server transport failed: {$detail}.
lsp-client-protocol-failed = Recite language server protocol failed.
lsp-client-lifecycle-failed = Recite language server lifecycle failed: {$detail}.
lsp-client-display-name = Recite
lsp-client-description = Language support for the Recite dialogue language.
lsp-client-untrusted-workspaces-description = Recite waits for workspace trust before starting a local language-server process.
lsp-client-configuration-title = Recite
lsp-client-configuration-path-description = Executable used to start the local recite-lsp language server. A bare name is resolved through PATH; a path is resolved relative to the project root.
lsp-client-configuration-args-description = Arguments passed to recite-lsp without a shell. The server currently speaks LSP over stdio.
lsp-client-configuration-project-root-description = Optional project root for language-server discovery. Relative paths are resolved from the first workspace folder. Leave empty to use the workspace folder.
lsp-client-action-stale = Recite code action is no longer applicable because the document changed.
lsp-client-action-closed = Recite code action is no longer applicable because the document closed.
lsp-client-action-reopened = Recite code action is no longer applicable because the document was closed and reopened.
lsp-client-action-expired = Recite code action expired before it was applied.
lsp-client-action-evicted = Recite code action was replaced by a newer action.
lsp-client-action-unknown = Recite code action is no longer available.
lsp-client-action-apply-failed = VS Code could not apply the Recite code action.
lsp-client-config-path-invalid = recite.lsp.path must be a non-empty string.
lsp-client-config-args-invalid = recite.lsp.args must be an array of strings.
lsp-client-config-project-root-invalid = recite.lsp.projectRoot must be a string.
lsp-client-config-project-root-needs-workspace = recite.lsp.projectRoot needs a workspace for relative paths.
lsp-client-not-running = Recite language server is not running.
vscode-command-import-title = Recite: Import from another tool…
vscode-command-export-title = Recite: Export project to…
vscode-command-validate-title = Recite: Validate
vscode-command-compile-title = Recite: Compile
vscode-command-extract-title = Recite: Extract messages
vscode-command-watch-start-title = Recite: Start watch
vscode-command-watch-stop-title = Recite: Stop watch
vscode-command-run-title = Recite: Run fixture
vscode-command-trace-title = Recite: Trace fixture
vscode-command-rename-title = Recite: Rename block or stable ID
vscode-command-rename-command-title = Recite: Rename block or stable ID
vscode-command-rename-prompt = New name
vscode-command-rename-placeholder = For example, start
vscode-command-rename-busy = Recite rename is already waiting for a response.
vscode-command-rename-document-required = Place the cursor in an open Recite document before renaming.
vscode-command-rename-unavailable = Recite could not prepare a rename at the cursor. Place it on a block name or stable ID.
vscode-command-rename-invalid = Recite returned an invalid rename response.
vscode-command-rename-stale = Recite rename was cancelled because the document or language server changed.
vscode-command-rename-apply-failed = VS Code could not apply the Recite rename.
vscode-command-rename-request-failed = Recite rename failed: {$detail}.
vscode-command-cli-path-description = Executable used for local Recite commands. A bare name is resolved through PATH; a path is resolved relative to the project root.
vscode-command-untrusted = Recite commands are unavailable until workspace trust is granted.
vscode-command-document-required = Open a saved Recite document before running this command.
vscode-command-document-unsaved = Save the current Recite document before running this command.
vscode-command-document-untitled = Save the current Recite document to a file before running this command.
vscode-command-document-changed = The Recite document changed before the command completed.
vscode-command-document-outside-root = The current Recite document is outside the configured project root.
vscode-command-workspace-required = Open a workspace before running this Recite command.
vscode-command-cli-path-invalid = recite.cli.path must be a non-empty string.
vscode-command-input-invalid = The supplied Recite command input is invalid.
vscode-import-format = Choose the import format
vscode-export-format = Choose the export format
vscode-import-inputs = Select dialogue files to import
vscode-conversion-destination = Enter the absolute path of a new output folder
vscode-conversion-confirm = Write the previewed conversion?
vscode-conversion-review = Review all changes and omissions in the Recite output before continuing.
vscode-conversion-continue = Continue to Confirmation
vscode-conversion-confirm-partial = Write the partial conversion?
vscode-conversion-write = Write Project
vscode-conversion-write-partial = Accept Partial Conversion
vscode-conversion-preview = Conversion preview: {$detail}
vscode-conversion-playable = The converted dialogue can play. Review any reported changes.
vscode-conversion-needs-repair = The converted sources need repair. Review the Recite output and fix the reported issues. Then run recite compile and recite project validate in the new folder. See MIGRATION.md if present.
vscode-conversion-no-preview = Recite could not preview the conversion. See the Recite output for details.
vscode-conversion-written = Created project at {$detail}
vscode-command-watch-running = A Recite watch is already running.
vscode-command-watch-not-running = No Recite watch is running.
vscode-command-watch-stop-timeout = Recite watch did not stop before the recovery deadline.
vscode-command-result = Recite command completed: {$detail}
vscode-command-content-diagnostics = Recite found content diagnostics: {$detail}
vscode-command-failure = Recite command failed: {$detail}
vscode-command-protocol-failure = Recite command protocol failed: {$detail}
vscode-command-watch-status = Recite watch status: {$detail}
vscode-command-compile-output-title = Choose the compiled Recite asset location
vscode-command-extract-output-title = Choose a messages catalog location
vscode-command-asset-title = Choose the compiled Recite asset
vscode-command-asset-filter = Recite compiled assets
vscode-command-block-title = Enter the Recite block name
vscode-command-block-prompt = Block name used by the fixture
vscode-command-block-placeholder = For example, start
vscode-command-fixture-title = Choose the runtime fixture
vscode-command-fixture-filter = Recite runtime fixtures
neovim-autocmd-description = Start Recite syntax and language tooling
neovim-callback-failed = Recite {$kind} callback failed: {$detail}
neovim-health-filetype-ok = .recite files use the recite filetype
neovim-health-filetype-error = .recite filetype registration is unavailable
neovim-health-lsp-executable-found = language server executable found: {$command}
neovim-health-lsp-executable-missing = language server executable not found: {$command}
neovim-health-lsp-install = Install Recite or set lsp.cmd to run recite lsp in require('recite').setup
neovim-health-query-found = Tree-sitter highlight query is on runtimepath
neovim-health-query-missing = Tree-sitter highlight query is not on runtimepath
neovim-health-parser-found = Tree-sitter parser is on runtimepath
neovim-health-parser-missing = Tree-sitter parser is not built or is not on runtimepath
neovim-health-parser-build = Build it from editors/recite-tree-sitter; see editors/recite-neovim/README.md
neovim-health-current-root = current project root: {$root}
neovim-health-open-buffer = Open a .recite buffer to inspect its project root
neovim-command-description = Recite structured command {$command}
neovim-command-document-required = Open a saved .recite document before running this command.
neovim-command-document-unsaved = Save the current .recite buffer before running this command.
neovim-command-document-changed = The source buffer changed while the command was running; its result was discarded.
neovim-command-input-invalid = Recite command inputs are incomplete or invalid.
neovim-command-cli-missing = Recite CLI executable not found: {$command}
neovim-command-output-derived = Compile output was derived as {$path}; pass an explicit output to choose another path.
neovim-command-result = Recite {$command} completed: {$detail}
neovim-command-content-diagnostics = Recite {$command} found content diagnostics: {$detail}
neovim-command-failure = Recite command failed: {$detail}
neovim-command-protocol-failure = Recite command protocol failure: {$detail}
neovim-command-watch-running = A Recite watch is already running.
neovim-command-watch-not-running = No Recite watch is running.
neovim-command-watch-stop-timeout = Recite watch did not stop cooperatively; terminating it.
neovim-command-watch-status = Recite watch: {$detail}

# Native writer localisation workspace
writer-write = Write
writer-localisation = Localize
writer-localise = Localise
writer-matching-entries = Matching entries
writer-catalogue = Catalogue
writer-translation-queue = Translation queue
writer-optional = Localisation is optional. Start when your story is ready.
writer-open-catalogue = Open PO catalogue
writer-no-entry = No matching current PO entry. Update this catalogue in your PO editor.
writer-untranslated = Untranslated
writer-review-pending = Review pending save
writer-reviewed = Reviewed
writer-needs-review = Needs review
writer-saved = Saved
writer-unsaved = Unsaved changes
writer-translation-saved = Translation saved to PO.
writer-placeholder = Write a translation…
writer-save = Save
writer-discard = Discard draft
writer-catalogue-path = PO catalogue path
writer-file-workflow = The same file can be edited in Recite or your preferred PO editor. Drafts remain in this window until saved.
writer-reload = Reload external changes
writer-reloaded = Catalogue reloaded from disk.
writer-close = Close
writer-open = Open
writer-po-catalogue = PO catalogue
writer-close-drafts = Save or discard PO translation drafts before closing Recite.
writer-open-drafts = Save or discard translation drafts before changing catalogue.
writer-reload-drafts = Save or discard catalogue drafts before loading external changes.
writer-empty-review = An empty translation cannot be reviewed.
writer-queue-scope = Catalogue lines · open a line in its full beat
writer-search = Search source, translation, scene or ID
writer-attention = Untranslated or awaiting review
writer-no-matches = No matching lines.
writer-previous = Previous
writer-next = Next

writer-compare = Compare external changes
writer-compare-help = For each changed line: source, your draft, then the current file version. Keeping drafts does not save them.
writer-keep-drafts = Keep my drafts
writer-use-file = Discard drafts and use file
writer-compared = External version accepted. Review your drafts before saving.

writer-incoming = Incoming prompts
writer-source = Source
writer-translation = Translation

writer-start-localisation = Start localisation
writer-add-language = Add language
writer-target-language = Translate into
writer-language-example = Search languages, native names or locale codes
writer-new-catalogue-path = Creates
writer-create-catalogue = Create catalogue
writer-cancel = Cancel
writer-create-project-scope = Translate project dialogue and schema text, including applied edits in this scene.
writer-create-document-scope = Translate this document and its schema text, including applied edits.
writer-create-help = Choose a language to see its catalogue location.
writer-creating-catalogue = Preparing the catalogue…
writer-catalogue-created = Catalogue created. Your translations can begin here.
writer-invalid-language = Choose a recognised language from the list. Search by name or a locale code such as fr-CA. The dialogue language is independent of the app language.
writer-gettext-missing = Catalogue creation needs gettext’s msginit. Install gettext and try again, or open an existing PO catalogue.
writer-creation-failed = The catalogue could not be prepared. No destination file was written.
writer-plural-unknown = The installed gettext has no plural rules for this language. Update its language data, or open a PO catalogue prepared with those rules. No file was created.
writer-catalogue-exists = A file already exists at this path. Choose another path, or open that catalogue to continue its translations.
writer-creation-changed = The source or translation drafts changed while preparing the catalogue. Try again with the current text.
writer-create-source-draft = Apply or discard the current field draft before extracting catalogue sources, so they match the manuscript.
writer-po-extension = Use a filename ending in .po for the new catalogue.
writer-create-incomplete = The whole project could not be read. Resolve its discovery errors before creating a catalogue.
writer-create-empty = There is no localisable text to extract yet. Add dialogue with stable IDs before creating a catalogue.

writer-choose-language = Choose language

writer-read-passage = Read line

writer-no-languages = No matching languages. Try a name or a registered locale code.

writer-unavailable-passage = No matching line in this project

writer-cofi-language = Welsh (Cofi)

writer-refresh = Refresh from source
writer-refresh-save = Update catalogue
writer-refresh-added = New entries
writer-refresh-changed = Changed source entries
writer-refresh-removed = Removed entries
writer-refresh-help = Translations and translator notes are retained. Changed source needs review; removed entries remain as obsolete records. Save or cancel this refresh.
writer-refreshed = Catalogue refreshed.

writer-source-updates = Source updates
writer-refresh-scope = Update scope
writer-refresh-scope-help = Includes all saved project scenes and the current unsaved writing. Updating this catalogue does not save your source files or change other languages.
writer-refresh-recheck = Check source updates
writer-refresh-done = Catalogue updated. Changed translations still need review; removed entries remain in the PO file.
writer-refresh-review = Review translations
writer-refresh-no-changes = No added, changed or removed source entries. You can still update extracted context notes.
writer-nearby-source = Nearby source · source order
writer-previous-source = Previous source · changes underlined
writer-current-source = Current source · changes underlined
writer-translator-notes = Translator notes

writer-source-changed = Source changed · needs review

writer-change-new = New line
writer-change-changed = Source changed
writer-change-removed = Removed line

writer-unified = Unified view
writer-side-by-side = Side by side
writer-draft-version = Your draft
writer-disk-version = File on disk
writer-missing-version = Not present in this version
writer-wording = Wording
writer-default-wording = Default wording
writer-plural-form = Form
# The CLDR plural category a plural form covers, named for translators.
writer-plural-category = { $category ->
    [zero] Zero
    [one] One
    [two] Two
    [few] Few
    [many] Many
   *[other] Other
}
writer-plural-and-more = and more
# A range of counts as a screen reader speaks it.
writer-plural-range = {$first} to {$last}
writer-plural-rule = Plural rule
writer-entry-editor = Edit translation
writer-comparison-resolution = Continue editing from
writer-compare-return = Use as editable draft

writer-preview = Try this scene
writer-restart-preview = Restart preview
writer-saving = Saving… You can keep editing.
writer-newer-edits-remain = New edits remain open. Save again or keep editing.
writer-preparing-preview = Preparing preview… You can keep editing.
writer-preview-inputs-changed = The scene or catalogue changed while preparing. Restart to preview the current version.
writer-close-preview = Return to writing
writer-continue = Continue
writer-true = True
writer-false = False
writer-condition-input = Test input requested
writer-acknowledge = Acknowledge completed
writer-effect-failed = Report failure
writer-preview-trace = What happened in this run?
writer-preview-stale = Source changed. Restart to preview the new version.
writer-awaiting-effect = Waiting for the game request
writer-sample-failure = Failure reported in the writer preview

writer-entry-plural-invalid = This entry does not match a valid Plural-Forms rule. Repair the catalogue metadata in your PO editor before saving; your draft is retained.

writer-external-structure-changed = The plural source or rule changed on disk. Your draft is retained. Resolve the catalogue structure before combining these versions.

writer-trial-inputs = Inputs for the next run

writer-trial-inputs-help = Restart uses these inputs and the open catalogue. The current run stays unchanged until then.

writer-source-only = Source text only

writer-include-drafts = Include unsaved translations

writer-trial-invalid-value = Enter a valid value of the indicated type.

writer-lookup-matched = Translation found

writer-lookup-missing = No usable translation

writer-trial-ended = Conversation ended

writer-trial-choice = Reply chosen

writer-trial-deferred = Collected for scene end

writer-trial-effect = Effect requested

writer-complete-source = Complete at cursor

writer-filter-completions = Filter suggestions

writer-no-completions = No suggestions at this position.
writer-finding-completions = Finding suggestions…
writer-completions-unavailable = Suggestions unavailable.
writer-diagnostics = Diagnostics

writer-return-translation = Return to translation

writer-trial-saved = Saved translations

writer-trial-drafts = Unsaved translations included

writer-source-revision = Source revision

writer-apply-draft = Apply draft

writer-discard-draft = Discard draft

# Structured reply rules
writer-rules-title = Reply rules
writer-rules-apply = Apply rules
writer-rules-discard = Discard rule changes
writer-rules-open = Open a reply to edit its rules.
writer-rules-return = ← Return to reply
writer-rules-source = Edit in Source
writer-rules-availability = Availability
writer-rules-always = Always available
writer-rules-make-always = Make always available
writer-rules-chosen = Destination effects
writer-rules-no-effects = No direct destination effects to edit here.
writer-rules-preserved = Other branch statements are preserved. Edit their structure in Source.
writer-rules-source-changed = The source draft has changed. Apply or discard it in Source before reopening these rules.
writer-rules-negate = Require the opposite
writer-rules-remove-negation = Not · remove negation
writer-rules-delivery = Delivery
writer-rules-remove = Remove
writer-rules-immediate = Immediate
writer-rules-blocking = Wait for acknowledgement
writer-rules-deferred = At scene end
writer-rules-search-values = Search values
writer-rules-choose-value = Choose a value
writer-rules-no-values = No matching values
writer-rules-add-effect = Add effect
writer-rules-add-condition = Add condition
writer-rules-choose-declaration = Choose a declaration
writer-rules-no-declarations = No matching declarations

writer-rules-destination = These edits affect every route into this destination.

writer-rules-group = Group conditions

writer-rules-match = Available when

writer-rules-all = All are true

writer-rules-any = Any is true

writer-open-documents = Open documents
writer-save-close-document = Save and close document
writer-close-document-draft = This document has unsaved changes. Save it before closing, or cancel to keep working.
writer-show-context = Show unchanged context
writer-hide-context = Hide unchanged context
writer-no-changes = No changes

writer-all-changes = Show all changes
writer-change = Change

writer-declarations = Declarations
writer-unknown-producer = Unknown producer · read-only
writer-declaration-condition = Condition
writer-declaration-effect = Effect request
writer-declaration-speaker = Speaker
writer-declaration-registry = Registry
writer-declaration-input = Input
writer-declaration-source-details = Inspect the owning source for the full declaration.
writer-bind-source = Open standalone source
writer-edit-declaration-source = Edit declaration source
writer-generate-schema = Save source and regenerate
writer-schema-current = Generated declarations match this source.
writer-schema-stale = Generated declarations differ from this source. Regenerate to use the changes.
writer-schema-read-only = Generated declarations are read-only. Open their standalone TOML source to edit them.
writer-browse-schema = Browse for standalone schema source
writer-source-saved = Source saved and declarations regenerated. Restart preview to use the changes.

writer-build-scenes = Build scenes
writer-build-saved = Build saved source
writer-save-build = Save changes and build
writer-build-all = All declared outputs
writer-build-scope = Build uses saved project sources and generated declarations. Unsaved drafts are excluded unless you save first. All project sources are validated; only the selected outputs are replaced.
writer-build-inputs = Source files
writer-building = Building saved source…
writer-build-cancelling = Cancelling build…

writer-rename-project = Rename beat
writer-rename-review = Review rename
writer-rename-apply = Apply rename
writer-rename-hint = Review every affected document before applying. Line IDs stay unchanged. Changes remain unsaved and can be undone together.
writer-rename-name = New beat name
writer-rename-from = Beat to rename
writer-rename-applied = Rename applied across the project. Save when ready.

writer-disk-draft-hint = This returns an editable draft without saving. The previous session is kept as a recovery copy, and Save checks the disk version again.
writer-disk-changed = An open document changed outside Recite. Your draft is still here.
writer-external-opened = Saved and handed to the system’s preferred application.
writer-save-external = Save and open externally
writer-compare-disk = Compare with disk

writer-use-editable-draft = Use as editable draft

writer-return-writing = Return to writing
writer-proposed-source = Proposed source

writer-back-declarations = Back to declarations

writer-search-declarations = Search declarations
writer-changes = Changes
writer-line = Line

writer-save-project = Save project

writer-external-opening = Opening the system’s preferred application…
writer-catalogue-changed = The catalogue changed outside Recite. Your translation drafts are still here.

writer-reload-schema-source = Keep recovery copy and reload source

writer-reload-producer = Reload producer registration
writer-producer-not-registered = No generation command registered. An adapter can supply recite.producer.toml to connect these declarations to their source.
writer-generating = Generating declarations…
writer-regenerate = Regenerate declarations
writer-configure-source-editor = Configure an editor command in recite.producer.toml to open this location.
writer-open-declaration-source = Open declaration source
writer-producer-finished = Declarations regenerated. Restart any preview to use the updated schema.

writer-reload-generated = Reload generated declarations

writer-gui-jobs-pending = A build or schema generation is still running. Cancel it here, then retry closing once it has stopped.

writer-gui-add-beat = Add beat

writer-gui-add-line = Add line

writer-gui-add-reply = Add reply

writer-gui-arrange = Arrange

writer-gui-arrange-automatically = Arrange automatically

writer-gui-beat-identifier-hint = Beat identifier · letters, digits and underscores · Enter to apply · Esc to cancel

writer-gui-cancel-opening = Cancel opening

writer-gui-cancel-running-jobs = Cancel running jobs

writer-gui-change-destination = Change destination…

writer-gui-change = Change…

writer-gui-complete-ctrl-space = Complete · Ctrl Space

writer-gui-configuration-file = Configuration file

writer-gui-connections = Connections

writer-gui-map-gesture-help = Dashed: return · Dotted: condition · Drag or scroll to pan · Ctrl+scroll to zoom

writer-gui-dismiss-message = Dismiss message

writer-gui-edit-source = Edit source

writer-gui-end-conversation = End conversation

writer-gui-fit = Fit

writer-gui-help = Help

writer-gui-connection-help = Hover or focus a connection to highlight its route. Select to navigate.

writer-gui-keep-editing = Keep editing

writer-gui-keep-recovery-copy-and-reload-disk = Keep recovery copy and reload disk

writer-gui-map-help = Map help

writer-gui-no-matching-saved-passages-try-fewer-words = No matching saved lines. Try fewer words.

writer-gui-no-matching-scenes-or-beats = No matching scenes or beats

writer-gui-none = None

writer-gui-open-a-project-first = Open a project first.

writer-gui-open-a-project-to-edit-its-settings = Open a project to edit its settings.

writer-gui-open-project = Open project

writer-gui-open-unsaved-translations = Open unsaved translations

writer-gui-passage-actions = Line actions

writer-gui-preview-limit = Preview limited to 32 entries · open the beat to read more

writer-gui-project = Project

writer-gui-project-settings-hint = Project manifest · changes affect everyone using this project.

writer-gui-project-settings = Project settings

writer-gui-refresh-project-context = Refresh project context

writer-gui-replies = Replies

writer-gui-reset-zoom = Reset zoom

writer-gui-save-all-translation-drafts = Save all translation drafts

writer-gui-scenes = Scenes

writer-gui-show-more-results = Show more results

writer-gui-source-read-only = Source · read only

writer-gui-target-is-outside-this-scene = Target is outside this scene

writer-gui-toggle-pinned-reference = Toggle pinned reference

writer-gui-try-scene = Try scene

writer-gui-unpin-reference = Unpin reference

writer-gui-user-preferences = User preferences

writer-gui-vim-help = Vim: h j k l navigate · / find · n N matches · gg G list ends · Ctrl+o / Ctrl+i history · Ctrl+w then h j k l panes · : commands (w / wa / q) · Escape leaves text entry

writer-workspace-script-view = Script

writer-workspace-map-view = Map

writer-workspace-source-view = Source

writer-workspace-writing-view = Writing view

writer-workspace-split-view = Script + Map

writer-workspace-commands = Commands

writer-workspace-go-to = Go to scene or beat

writer-workspace-focus-writing = Focus writing

writer-workspace-exit-focus = Exit focus writing

writer-workspace-reading-size = Reading size

writer-workspace-source-size = Source size

writer-workspace-ui-scale = Interface text scale

writer-workspace-resize-script = Resize script pane

writer-workspace-resize-drawer = Resize scene drawer

writer-workspace-open-script = Open script

writer-workspace-undo = Undo

writer-workspace-redo = Redo

writer-workspace-save = Save

writer-workspace-save-all = Save project

writer-workspace-command-unavailable = Unavailable in the current view

writer-command-sidebar = Show or hide the scene list
writer-command-copy-link = Copy link
writer-command-coverage = Check coverage
writer-command-back = Back
writer-command-forward = Forward
writer-command-find = Find scene or beat
writer-command-next-match = Next search match
writer-command-previous-match = Previous search match
writer-command-pane-left = Focus pane left
writer-command-pane-right = Focus pane right
writer-command-pane-up = Focus pane above
writer-command-pane-down = Focus pane below
writer-command-close-application = Close application
writer-command-open-source = Open source in editor

writer-workspace-command-search = Find an action…

writer-workspace-go-to-search = Find a scene or beat…

writer-workspace-no-command-results = No matching actions

writer-workspace-close-commands = Close commands

writer-workspace-decrease = Decrease

writer-workspace-increase = Increase

writer-workspace-presentation = Reading and layout

writer-workspace-menu = Workspace
writer-rules-actions = Condition actions
writer-prose-replace = Replace with “{$replacement}”
writer-prose-add-word = Add “{$word}” to the project dictionary
writer-prose-applied = Suggestion applied. Save when ready.
writer-prose-stale = The text changed since this suggestion. Try again once prose checking catches up.
writer-prose-draft-pending = Apply or discard the draft before using a suggestion.
writer-prose-busy = Finish the current editor action before using a suggestion.
writer-prose-word-added = Added “{$word}” to the project dictionary.
writer-prose-word-listed = “{$word}” is already in the project dictionary.
writer-prose-dictionary-failed = The project dictionary could not be updated: {$detail}
writer-prose-spelling = Line {$line} · Possible misspelling “{$text}”
writer-prose-note = Line {$line} · “{$text}”: {$detail}
writer-prose-count = { $count ->
    [one] {$count} spelling or grammar note
   *[other] {$count} spelling and grammar notes
}
writer-finding-mark = To check: {$beat}
writer-finding-row = {$beat} · check
writer-finding-count = { $count ->
    [one] {$count} beat to check
   *[other] {$count} beats to check
}
writer-finding-saves = {$beat}: some players who saved here in {$release} will lose their place because { $cause ->
    [block-removed] the beat was removed or renamed
    [landmark-removed] a line or reply was removed
    [landmark-moved] a line or reply moved to another beat or condition
    [landmark-ambiguous] replies offered together are now split up
    [branch-removed] the condition they were in was removed
   *[other] something before where they saved was added, removed or edited
}.
writer-finding-translation = {$beat}: { $count ->
    [one] {$count} line or reply needs
   *[other] {$count} lines or replies need
} translating into {$languages}.
writer-finding-project = {$file}: {$text}
writer-finding-project-help = {$file}: {$text} · {$help}
writer-finding-project-count = { $count ->
    [one] {$count} project warning
   *[other] {$count} project warnings
}
writer-finding-more = { $count ->
    [one] {$count} more to check
   *[other] {$count} more to check
}
writer-release-heading = Players’ saves
writer-release-offer = Enter the release your players have, and Writer marks the beats where they would lose their place.
writer-release-field = Git tag or compiled file
writer-release-help = For example, v1. If you’re not sure, ask whoever builds your game.
writer-release-review = Review change
writer-release-change = This sets the release to {$release}:
writer-release-apply = Apply change
writer-import-playable = Playable conversion
writer-import-playable-partial = Playable with reported changes
writer-import-needs-repair = Project needs repair
writer-import-repair-help = Fix the reported issues, then build and validate the project. See MIGRATION.md if present.
writer-import-save-for-repair = Save sources for repair
writer-import-saved-for-repair = Sources saved for repair
writer-release-set = Saves are compared with {$release}.

cli-import-file = {$input} becomes {$output}: { $blocks ->
        [one] {$blocks} block
       *[other] {$blocks} blocks
    }, { $lines ->
        [one] {$lines} line
       *[other] {$lines} lines
    }, { $choices ->
        [one] {$choices} choice
       *[other] {$choices} choices
    }
cli-import-speakers = speakers: {$speakers}
cli-import-game-code = wrote game code to {$path}
cli-import-no-game-code = wrote no game code: this dialogue has no conditions, effects or variables
cli-import-no-game-schema = wrote no game code: the project has no schema
cli-import-left = { $count ->
        [one] {$count} passage is
       *[other] {$count} passages are
    } marked TODO for you to convert: follow {$path}, or give it to an LLM
cli-import-check-missing = {$place}: "{$text}" isn't in the project
cli-import-check-missing-id = {$place}: `@{$id}` isn't in the project: "{$text}"
cli-import-check-changed = {$place}: "{$text}" was "{$original_text}" in {$original}
cli-import-check-speaker = {$place}: "{$text}" is said by {$speaker}, but by {$original_speaker} in {$original}
cli-import-check-unread = {$place}: Recite can't read this line, so check it yourself
cli-import-check-rest = the project has the same text for the other { $count ->
        [one] {$count} line or choice
       *[other] {$count} lines and choices
    }
cli-import-check-same = the project has the same text for { $count ->
        [one] {$count} line or choice
       *[other] all {$count} lines and choices
    }
cli-import-preview = nothing written; to write the project, run:
cli-import-preview-partial = nothing written; to write the project anyway, run:
cli-import-playable = The converted dialogue can play. Review any reported changes.
cli-import-needs-repair = The converted sources need repair before they can play. Review the findings above before writing.
cli-import-repair-written = Fix the reported issues, then run recite compile and recite project validate in the new folder. See MIGRATION.md if present.
cli-import-guide-write-repair = Save these partial sources for repair?
cli-import-invalid = nothing can be written until the errors above are fixed
cli-error-import-non-utf8-path = {$path} is not a UTF-8 path
cli-error-import-repeated = {$path} is given more than once
cli-error-import-same-destination = {$first} and {$second} would both become {$destination}; rename one of them
cli-import-guide-intro = press Enter for the answer in [brackets]; nothing is written until the end, and Ctrl+C stops
cli-import-guide-column-from = from column {$column}
cli-import-guide-column-unused = not used
cli-import-guide-found-one = found {$path} ({$tool})
cli-import-guide-found-many = found { $count ->
        [one] {$count} {$tool} file
       *[other] {$count} {$tool} files
    }:
cli-import-guide-found-tools = found stories in more than one format:
cli-import-guide-tool-option = {$tool}, { $count ->
        [one] {$count} file
       *[other] {$count} files
    }
cli-import-guide-which-tool = which do you want to import?
cli-import-guide-all = import all of them?
cli-import-guide-which-files = which ones, by number?
cli-import-guide-start = which file does the story start in?
cli-import-guide-none-here = no Yarn Spinner, Ink, Twee, JSON or CSV stories in this folder
cli-import-guide-none-in = no Yarn Spinner, Ink, Twee, JSON or CSV stories in {$folder}
cli-import-guide-where = which file or folder holds the story?
cli-import-guide-missing = nothing is at "{$path}"
cli-import-guide-not-story = "{$path}" isn't a story recite import can read
cli-import-guide-mapping-file = read the columns as {$path} describes?
cli-import-guide-columns = columns in {$path}:
cli-import-guide-columns-confirm = use these columns?
cli-import-guide-columns-choose = choose a column for each, by number:
cli-import-guide-column-taken = {$column} is already the {$role}
cli-import-guide-role-text = dialogue text
cli-import-guide-role-block = block, node or passage
cli-import-guide-role-id = line ID
cli-import-guide-role-speaker = speaker
cli-import-guide-role-target = where it goes next
cli-import-guide-none = none
cli-import-guide-schema = check speakers against {$path}?
cli-import-guide-which-schema = check speakers against which schema?
cli-import-guide-game = Recite can write the game code for this dialogue:
cli-import-guide-which-game = which one do you use?
cli-import-guide-write-partial = { $count ->
        [one] {$count} warning above.
       *[other] {$count} warnings above.
    } write the project anyway?
cli-import-guide-save-mapping = save these columns to {$path} so you can import later?
cli-import-guide-folder = which folder should the project go in?
cli-import-guide-folder-exists = "{$path}" already exists; choose another folder
cli-import-guide-nothing-written = nothing written
cli-import-guide-enter-yes-no = enter yes or no
cli-import-guide-enter-number = enter a number from 1 to {$count}
cli-import-guide-enter-numbers = enter one or more numbers from 1 to {$count}
cli-import-guide-enter-number-or-none = enter a number from 0 to {$count}
cli-import-guide-yes = [yes]
cli-import-guide-no = [no]
cli-error-import-no-inputs = name the files to import, or run recite import in a terminal to be guided
cli-error-import-format-unknown = can't tell which tool {$path} was written for; add --from with json, csv, twee, ink, yarn or articy
cli-error-import-stories-mixed = {$path} contains stories from both {$first} and {$second}; choose one with --from
cli-error-import-separate-projects = {$first} and {$second} are separate projects; import them one at a time
cli-error-import-no-story = no dialogue to import in {$path}
cli-error-import-yarn-project = can't read {$path}: {$problem}
cli-error-import-check-unsupported = --check only compares .ink, .twee and .yarn files
cli-error-import-formats-mixed = {$first} and {$second} were written for different tools; import them separately
cli-help-command-import = Bring dialogue from another tool into a new Recite project. Run it without files to be asked what to import; with files, nothing is written until --output
cli-help-arg-import-input = Files, folders or Yarn Spinner projects to import, all in one format. The dialogue starts in the first file unless the story sets its own start. Recite never edits them. Leave them out for a guided import
cli-help-arg-import-from = Format of the files: json, csv, twee, ink, yarn or articy. Use --from articy for a manifest/package export. Other formats can be inferred from the extension
cli-help-arg-import-mapping = JSON field mapping file, required for JSON and CSV inputs
cli-help-arg-import-game = Also write the game code for variables, conditions and effects: unity, godot or typescript
cli-help-arg-import-output-dir = New folder to write the project into
cli-help-arg-import-guide-root = Make paths in MIGRATION.md relative to the final project folder when writing to a temporary folder
cli-help-arg-import-check = List each line or choice of .ink, .twee or .yarn files that's missing or changed in the project you imported them into
cli-help-arg-import-accept-partial = Write the project even though some items were skipped or changed, once you've reviewed them

writer-preparing-script = Preparing Script… You can keep editing.
