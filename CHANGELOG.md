# Changelog

Notable changes to Recite are documented here, following
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Dialogue source and author-visible IDs
written for a published preview keep compiling, or the release that changes them ships an automated
migration. Compiled assets, snapshots, the Rust API, the C ABI and Writer may change between minor
versions before 1.0.

## [Unreleased]

- **Breaking in 0.4.0.** Builds and game loaders now use flat `.recitec` assets. Convert an existing
  MessagePack asset with `recite upgrade` to keep its save identity without recompiling. Rust
  compiler callers use `CompileRequest::asset_bytes` and the `bytes` output field. Rust hosts can
  borrow flat assets with `FlatDialogue::read` or transfer ownership with
  `LoadedDialogue::from_vec`. The legacy asset decoder is now private to the CLI. Session saves and
  FFI payloads keep their existing formats.
- Run `recite lsp` to start the language server. The installers, Homebrew and Nix also provide
  `recite-lsp` for existing editor configurations. If you installed the separate Homebrew server,
  run `brew uninstall recite-lsp` before upgrading `recite`.
- Writer and the language server mark text that needs translating as you write. In Project settings,
  you can name the release players have, and Writer marks where an edit would make their saves lose
  their place.
- `recite-bevy` can now play more than one dialogue at once, such as barks during the main
  conversation. Each extra one is a `ReciteSession` component on its own entity.
- In Bevy, you can define each effect and condition as a Rust type with a handler. A rename or a
  missing handler then shows up when you build the game, validate its dialogue or load a scene, not
  when the line plays.
- In Unity and Godot, `recite schema bindings` writes a type for each effect and condition in your
  schema, and `ReciteDialogueRunner` and `ReciteDialogueNode` take a handler for each. Exporting the
  schema and `recite watch` update the file, and `recite project validate` fails when it is out of
  date. If your writers and programmers work in different languages, use `code_name` to give a
  schema entry a second name for code.
- In TypeScript, a missing handler or a wrong argument is now an error when you compile your game,
  not when the line plays. `recite schema bindings` writes a type for each effect and condition. In
  `@plethu/recite-runtime`, `Session` can now check a scene for calls it can't handle, and reload a
  rebuilt scene without restarting the conversation.
- Conditions accept `!`, `&&` and `||` alongside `not`, `and` and `or`. You can mix them, and the
  formatter keeps the spelling you chose.
- You can name condition and effect arguments, as in `transfer(from=bay_two, to=bay_four)`. Passing
  two arguments of the same type without names now warns, because reordering the schema would swap
  them without an error. The dialogue still compiles, and `recite upgrade` adds the names. Editors
  complete them as you type.
- Speakers, conditions, effects and other names in a schema can now be in any script. Dialogue could
  already be in any language, but writers had to switch to unaccented Latin letters to name things
  in their own game. The same name can be typed in ways that look alike but don't match, so errors
  say which character is different, and editors can fix it.
- Markup tags can now use any script, such as `[強調]`, once the schema declares them. Other
  brackets around accented or non-Latin text stay plain text.
- Editors now suggest your schema's markup tags when you type `[`.
- A backslash before `[` stops a bracketed word such as `\[sic\]` from being read as a markup tag.
  The game receives both backslashes as written.
- Choices and single-form lines keep `plural` as game metadata. If a two-form line already uses that
  key as metadata, `recite upgrade` keeps its `bind=` fields and tells you why.
- Blocks, speakers, metadata keys and enum values with names such as `l'été` or `1st` now get a
  warning. They still work, but 0.4.0 won't accept them, because it uses one rule for every name.
- Writer and commands such as `recite export` now show warnings about a project's settings and
  schema, such as names 0.4.0 won't accept. An unreadable dialogue file no longer hides errors in
  the schema during a build.
- In Bevy debug builds and the Godot and Unity editors, dialogue edits now show up in a running
  conversation without restarting it.
- `recite import` now writes `original-names.toml`, which lists each block name and ID it changed
  beside the original. These names survive a round trip through Recite JSON.
- Writer and VS Code can preview an import or export before you choose where to write it. The
  preview warns when a choice hidden in Ink will appear locked in Recite. Writer exports the project
  saved on disk and keeps your unsaved edits open.
- `recite import --from articy` reads straight-line dialogue and translations from articy:draft X
  manifest and package exports. It flags branches and scripts that need manual migration.
- `recite export --to script` writes a project's dialogue as a Markdown or HTML script for table
  reads and recording sessions. `--locale` writes a translation.
- You can export a project to Ink, Yarn Spinner or Twine with `recite export --to ink`, `yarn` or
  `twee`. Translations are included, and line IDs are the same in Ink and Yarn Spinner. Add `--game
  unity` (Ink and Yarn Spinner) or `--game typescript` (Ink) to get the game code for your effects,
  conditions and placeholders.
- `recite export --to json` writes a project's dialogue, translations and schema as one JSON file,
  for custom engines and tools. `recite import` turns it back into a project. The format is
  documented in
  [`recite-dialogue-v1.schema.json`](https://github.com/plethu/recite/blob/main/schemas/recite-dialogue-v1.schema.json).
- `recite import` now reads options, conditions, commands, hashtags, headers, markup and plurals
  from Yarn Spinner. Variables become conditions and effects: `<<if $gold >= 3>>` becomes `:if
  gold_at_least(3)`. Add `--game unity`, `godot` or `typescript` to get the game code for them.
- `recite import` now reads whole Ink stories: nested choices and gathers, stitches, conditions,
  variables, visit counts, `EXTERNAL` functions, tags and `INCLUDE` files. `--game` works for Ink
  too.
- `recite import` now reads whole Twine stories written for SugarCube or Harlowe: links, conditions,
  variables, visit counts, styled text and your own macros. `--game` works for Twine too.
- You can now give `recite import` a folder instead of listing every file in a story. It also finds
  the files an Ink story includes. For Yarn Spinner, it imports a project's scripts and translations
  from its `.yarnproject` file.
- Translations can now show the count in any plural form. Before, this was an error in the first
  form, which languages such as Russian and Japanese use for more than one count.
- When `recite import` can't convert part of an Ink, Twine or Yarn Spinner story, such as a shuffle
  or `<<once>>`, it leaves a `# TODO:` comment there and imports the rest. The new project includes
  `MIGRATION.md`, with an example of each in Recite for you or an LLM to follow. Then `recite import
  --check` lists any missing or changed lines.
- `recite stats` counts words per speaker and in the player's choices, estimates reading time and
  lists the longest stretches without a choice.
- `recite report --since REF` shows a reviewer what a change does to the dialogue, in one place:
  - lines and choices added, revised or removed
  - removed IDs, whose translations and saves no longer match
  - how many saves still resume, and where the rest fall back
  - new or revised lines and choices that no fixture reaches
  - how many entries in each translation catalogue need translation or review

  `--format markdown` writes it as a pull request comment, and the team guide has a GitHub Actions
  workflow that posts it on each pull request.
- A fixture can name the scene it plays with `scene` under `[dialogue]`. `recite run`, `trace`,
  `coverage` and `report` then start it at that scene's start block. A fixture that names no scene
  still runs from every scene's start block, with a warning when the project has more than one. The
  scene becomes required in 0.4.0: a fixture written for one scene rarely fits another, and running
  each fixture once keeps reports quick on large projects. `recite upgrade` adds `scene` to each
  fixture that runs in only one scene.
- Fixtures now list the choices to take in play order, as `choices` under `[dialogue]`:

  ```toml
  [dialogue]
  scene = "bounty"
  choices = ["ask_mill", "ask_orla", "leave"]
  ```

  This replaces the `[choices]` table keyed by line or block ID. It couldn't tell apart two prompts
  in one block, and a hub meant counting visits yourself. The new list reads like the conversation.
  A run now fails if the next choice isn't on offer, or if any are left over at the end. `recite
  upgrade` converts existing fixtures. The old table still works, with a warning, until 0.4.0.
- `recite play --record tests/bounty.toml` saves what you choose as a fixture once the scene ends.
  If the fixture already exists, it plays what it can and asks you for the rest.
- When a Writer preview ends, you can save what you chose as a fixture.
- `recite coverage` reports unreachable dialogue and says why. `--generate-missing` writes fixtures
  for reachable dialogue you haven't covered.
- In multi-scene projects, `recite coverage` is faster, and each scene's report lists only blocks it
  can reach. A `--require` item now passes if any scene's fixtures visit it.
- `recite project validate` now checks fixtures too, without running them. A project that passed
  before will fail if a fixture can't be read, names a scene the project doesn't declare, or lists a
  choice that isn't in the dialogue or can't be reached from its scene.
- The language server now works in fixtures. It completes choices by ID or wording, shows what each
  one says, and reports the same errors as `recite project validate`.
- Renaming a choice, in an editor or with `recite id rename`, also updates the project's fixtures.
  In VS Code, you no longer need to open every affected file first.
- Renaming a block in an editor now also updates `recite.project.toml` and the project's fixtures.
  Writer now updates the fixtures too.
- In long files, prose checking no longer slows down completions and hovers in editors, or delays
  marks in Writer. After an edit, it checks only the text you changed.
- Switching git branch or importing assets no longer freezes completions and errors in large
  projects. In VS Code, they also update straight away when you delete, move or rename a folder of
  dialogue.
- The `recite play` screen no longer cuts off the latest events when a long one wraps.
- `recite save impact --since`, `recite report` and the language server check out only the manifest,
  the schema and the `.recite` files of a revision, so a repository that also holds the game's art
  and audio stays quick to compare against.
- The language server reports a save fallback once, rather than once for each scene that uses the
  block. Grouping a removed block's fallbacks no longer grows with the square of the number of
  scenes.
- Checking whether a save point still resumes no longer slows down as a project gains source files
  or as its blocks grow longer. This covers `recite save impact`, `recite report`, `recite watch`
  and the language server. Sessions share their asset's list of source files, so starting or
  resuming one no longer copies it.
- `recite report` and `recite save impact --since` build the revision and the working tree at the
  same time, and check a valid project's sources once rather than twice. When the manifest, schema
  and sources are the same at the revision, `recite report` reports that no dialogue changed without
  building either side. For translation counts, it extracts only the source files with added or
  revised lines and choices, and refreshes only those catalogue entries.
- Save impact checks a project's blocks on up to four threads, in `recite save impact`, `recite
  report`, `recite watch` and the language server.
- `recite compile` and `recite watch` encode a project's dialogue once for all its scenes, rather
  than once for each scene.
- Fixture runs in `recite run`, `trace`, `coverage` and `report` no longer slow down as the project
  gains blocks or as a run makes more choices.
- In `recite-build`, `build_dialogue`, `dialogue_at_revision`, `load_dialogue` and
  `load_baseline_dialogue` build a project's dialogue once and return it as a `DialogueBuild`, with
  every asset ID it's written under. Recite compiles all of a project's sources together, so every
  scene's asset holds the same dialogue. Building each asset separately made large projects slow to
  compare. `DialogueBuild::into_asset` returns the dialogue under one asset ID. `build_discovered`,
  `project_at_revision`, `load_assets`, `load_baseline` and `CompiledAssets` are deprecated and will
  be removed in 0.4.0.
- For tools built on Recite's crates:
  - `recite_build::PreparedDialogue` reads and fingerprints a project's inputs before compiling, so
    two projects can be compared before either is built.
  - `DialogueBuild::first_asset_missing_from` returns the first asset ID that one build writes and
    another doesn't.
  - `recite_config::find_project_root` finds a project's directory without reading its files.
  - `recite_core::compiled::encode_compiled_dialogue_under` encodes one dialogue under several asset
    headers.
  - In `recite_core::po`, `PoDocument::restricted_to` cuts a catalogue down to the given contexts,
    so those entries refresh as they would in the whole catalogue.
  - `recite_compiler::pot::extract_accepted_pot` extracts entries from sources a build has already
    accepted, without checking them again.
- A fixture can now list several values for a condition. The run uses the next one each time the
  condition is checked, so one fixture can test a condition that changes after an effect, such as a
  quest's stage after the quest starts.
- Cleaned up and aligned some confusing naming in the
  [preview API](https://docs.rs/recite-runtime/latest/recite_runtime/preview/) as follows:
  - `PreviewCommand::Answer { answer, .. }` → `PreviewCommand::Resolve { result, .. }`
  - `PreviewSession::answer` → `PreviewSession::resolve`
  - `ConditionAnswer` → `PreviewConditionResult`
  - `PreviewConditionResult::from_answer` and the conversion from `&ConditionAnswer` are removed,
    because the two are now the same type.

  Run `recite upgrade` to apply these changes to your Rust code. `ConditionAnswer` is deprecated and
  will be removed in 0.4.0.
- The Writer Flatpak bundle is back.
- Editors that use the language server now colour `@id`s and the names your schema declares, even
  without Recite's syntax highlighting, so a misspelled speaker or effect stays plain. A line that
  doesn't name a speaker shows who says it. Each block shows how many links lead to it, which makes
  a block nothing reaches easy to spot.
- `recite fmt` formats `.recite` files, changing only whitespace. `--check` fails if a file needs
  formatting. The language server formats with the same rules.
- `[format] indent` in `recite.project.toml` sets the indent: `2` (the default), `4` or `"tab"`.
  Formatting, quick fixes and Writer follow it.
- The parser no longer silently drops a line it can't place by indentation. It reports
  `RECITE_PARSE007` or `RECITE_PARSE001` instead, and an indented `::` header starts a new block.
- A waiting prompt can be re-checked after the game's state changes, so a choice whose `requires=`
  now holds unlocks without leaving the prompt: `recheck_prompt` in the Rust runtime,
  `ReciteRequest::RecheckPrompt` in Bevy, `recheck_prompt()` in Godot, `RecheckPrompt()` in Unity,
  `recheckPrompt()` in JavaScript and `recite_session_recheck_prompt` in the C ABI, whose version
  moves to 0.10. The playground re-checks the open prompt when you change a condition.
- For a condition named `…_at_least` that takes one whole number, the playground shows a 0–100
  slider. The condition holds when the slider is at or above that number, like a stat check. The
  angel and the devil now have a third reply to unlock.
- You can now declare the values the game supplies under `[inputs]` in a schema, each as `string`,
  `int`, `float` or `bool`. A placeholder such as `{gold}` reads the matching input, so a line
  doesn't need `bind=`. In a project with a schema, any undeclared placeholder is an error. With
  `bind=`, you had to repeat a value's name in the game and its type on each line. Two lines could
  give the same value different types, and renaming it meant editing every line that used it. The
  schema already lists what the game provides (speakers, conditions and effects), so inputs go there
  too. A plural line now uses `plural=letters_remaining` for its count. That makes `plural` a
  reserved header key, so it can no longer be used as metadata. Schemas without inputs keep their
  fingerprints, so compiled assets built against them stay current.
- Placeholders now show whatever value the game supplies, regardless of the type declared on `bind=`
  or the input. Before, the runtime rejected a mismatched type and stopped the scene. The declared
  type doesn't change how a value prints, so that check protected nothing. A plural line's count
  still has to be a whole number, because it determines which plural form to show.
- `recite upgrade` is a new command that rewrites a project for Recite's breaking changes. Each
  breaking change has a migration that finds the old syntax itself. Projects don't need to record
  which release they were written for, and running the command again changes nothing. Every
  migration finishes planning before anything is written. Pass `--dry-run` to list the lines that
  would change. The first migration, `inputs`, rewrites lines and choices that use
  `bind=(name:type=$value)`. It replaces `{name}` with `{value}`, sets a plural line's count to
  `plural=value` and updates the translation catalogue entries for those lines. If you pass
  `--schema-source` with the standalone TOML file the project's schema is exported from, it declares
  the needed inputs and exports the schema again. Without `--schema-source`, lines that need a new
  input keep `bind=`. So does a line the migration can't rewrite without changing what it means.
  Held lines are listed with the reason, and the command still exits 0. Recorded and approved voice
  lines stay current. `bind=` keeps working until it is removed in 0.4.0. Keeping two ways to write
  the same thing means docs, examples and editor support all have to cover both.
- Editors and Writer now support inputs. Typing `{` in a line or choice brings up completions for
  the schema's inputs with their types, and a line's `plural=` filters to whole-number inputs. VS
  Code, tree-sitter, Neovim and Helix highlight a line's `plural=` value as a placeholder. Writer's
  declarations sheet lists inputs, and the preview has fields for their values under "Input values".
  The
  [source format reference](https://recite.plethu.co.uk/reference/source-format/#placeholders-and-plural-lines)
  now covers placeholders, plural lines and `[inputs]`.
- When Recite can't read one of a project's files, such as a `.recite` file that isn't UTF-8,
  commands that read the whole project now name the file and stop. Before, several skipped it and
  could still succeed.
- Commands and editors now refuse a schema outside the project folder, such as
  `../shared/schema.json`. Before, `recite validate src` and `recite compile` skipped it without
  telling you, and dialogue the game couldn't run still compiled. If your project uses one, copy it
  into the folder and change the path in `recite.project.toml`. The folder then builds on its own
  for anyone who checks it out.
- An image, sound or other non-dialogue file no longer stops a project compiling because it's linked
  from outside or its name isn't valid UTF-8.
- Recite and Writer now accept project files that start with a UTF-8
  [byte order mark](https://en.wikipedia.org/wiki/Byte_order_mark). Saving a file that had one keeps
  the mark.
- `recite coverage`, `run` and `trace` now name the missing asset when a project hasn't been
  compiled, instead of saying it has no fixtures.
- In `recite-config`, `ProjectDiscoveryReport::files`, `ProjectManifest::find_catalogs` and
  `find_fixtures` return an `Incomplete` error when anything can't be read. They replace
  `documents`, `catalogs`, `discover_catalogs` and `discover_fixtures`, which made it easy to miss
  that files had been left out. The old methods are deprecated and will be removed in 0.4.0. To use
  the readable files anyway, call `Incomplete::into_readable`.

## [0.3.1] - 2026-12-15

Recite 0.3.1 plays compiled dialogue in JavaScript, and its language server can run in a browser.
Dialogue source, IDs, compiled assets, saves and Rust code from 0.3.0 keep working unchanged.

- Added `@plethu/recite-runtime`, a runtime-only JavaScript package for playing compiled `.recitec`
  files. It includes TypeScript types and returns the same output and error codes as the engine
  adapters. See the [JavaScript guide](https://recite.plethu.co.uk/adapters/javascript/).
- `recite_lsp::Session` answers language server messages one at a time on the caller's thread,
  without stdio or worker threads. With `recite-lsp`'s default `stdio` feature and `recite-config`'s
  default `host` feature turned off, both build for WebAssembly. The documentation site's playground
  runs the language server this way.

## [0.3.0] - 2026-12-13

Recite 0.3.0 ships with Writer 0.1.1. `recite import` now turns stories from Yarn Spinner, Ink,
Twee, JSON or CSV into playable projects, and walks you through it when run without files. Writer
works with screen readers on current Linux desktops again. Several public Rust types are now
`#[non_exhaustive]` and a few functions borrow their arguments, so Rust code built against 0.2 may
need the updates listed below.

- `recite import` now builds full projects. It reads every file of a story at once, resolves jumps
  between them, and with `--output <DIR>` creates a folder containing `recite.project.toml`, the
  sources under `src/`, a copy of `--schema` and the built scene, so `recite play` works straight
  away. Without `--output`, it previews what each file becomes and prints the command to write it.
  Blocks keep their names from the source tool instead of turning into `block_` hashes, except where
  Recite needs to adjust them (`The Cellar` becomes `The_Cellar`).
- Running `recite import` in a terminal with no files starts a guided import. It lists the stories
  in the folder, asks which one to bring in, which file it starts in (and, for JSON or CSV, which
  column holds what), previews the result, and asks where to write the project. `--from` is optional
  when the file extensions identify the format.
- `recite import` prints readable output, with items to review shown like other diagnostics.
  `--format structured` returns the report through the structured protocol, replacing the JSON it
  printed before. The report now has a `files` list (one generated source per input) in place of
  `file`, `source` and `mappings`. `--source-id`, `--no-default` and `--target-source` have been
  removed, since multi-file imports no longer need assembling by hand.
- Writer works with screen readers again on Linux desktops with at-spi2-core 2.61 or later, which
  removed the setting Writer waited for, so it never registered with Orca there. Values are read out
  as text, and screen readers announce which scene is open.
- In Writer, assistive technology can reach map cards outside the visible area and scroll them into
  view, including at 200% scale where off-screen cards were missing.
- Writer shows speakers by their schema display name, including in Find, the speaker slip, Source
  updates and Preview.
- Writer's Configure preview slip can restart the preview. Picker results quote the matching script
  line with the source around it, and plural form labels say which counts each form covers.
- Writer waits out a moment's hold on the editor lock before refusing a save, and returns focus to
  where it was after writing focus.
- Writer's sheet and preview heads keep captions and actions apart when they wrap or stack, and
  Preview's actions stay on one row under the title where they fit. The repair banner's lead-in sits
  on its message's baseline.
- `recite_runtime::restore_session` borrows its snapshot and
  `recite_config::UserConfigStore::update` borrows its edit; pass a reference where you passed the
  value. Several small value types are now `Copy`.
- `recite_bevy::ReciteOutput` is marked `#[non_exhaustive]`, so a later release can add a field to
  it without breaking games that read it. Code outside `recite-bevy` can read its fields but can no
  longer build one with a struct literal or destructure one exhaustively.
- The `recite_core::project` structs for `recite.project.toml` and `recite-config`'s user
  configuration structs are `#[non_exhaustive]`, so a later release can add a setting without
  breaking code that reads them. Outside those crates, build one by loading it, or from its
  `Default` where it has one.
- The `recite_core::schema` declaration structs, `CompileOptions` and `recite_adapter::StartRequest`
  are `#[non_exhaustive]` too. Each has a constructor that takes the fields the schema format or
  request requires, or a `Default` where nothing is required; set any other field on the result.
  `SpeakerDefinition::named` builds a speaker with a display name.
- `recite_bevy::ReciteRequest::Start` and `Restore` take a struct instead of listing their own
  fields. Where you wrote `ReciteRequest::Start { asset, block_id, locale, variant }`, build a
  `ReciteStart::new(asset)`, set any of those fields on it, and send `ReciteRequest::Start(start)`;
  `ReciteRequest::start(asset)` still covers the plain case. `Restore` works the same way with
  `ReciteRestore::new(asset, snapshot)`, then its `variant` and `options` fields.
- `ReciteStart`, `ReciteRestore`, `ReciteAssetImport`, `ReciteAssetStatus`, `ReciteAssetFreshness`,
  `recite_compiler`'s `CoverageItem` and `CoverageCounts`, and `recite_parser::ReciteSyntaxKind` are
  `#[non_exhaustive]`, so later 0.3 releases can extend them without a breaking change.
- `UiLocale` and `UiLocaleError` move from `recite-ui` to `recite-config`, which owns the
  `ui.locale` setting. `recite_ui::UiCatalog::load` takes the resolved language, and
  `UiCatalog::load_default` loads the default.
- `recite-ui`, `recite-import` and `recite-fixture` are internal to Recite's tools, like
  `recite-prose`: they're published so the tools install from crates.io, without an API stability
  promise, and the tools depend on them at the exact release version.
- Release downloads no longer include `recite bench`, reducing `recite` by about 10% to 27.6 MB on
  Linux x86_64. To install `recite` with `bench`, run `cargo install recite --features bench`.
- A Bevy visual example in `examples/bevy/visual-dialogue` draws a dialogue box with the speaker,
  the line and numbered choices. `ReciteRequest::start(handle)` starts a session at its default
  block.
- This release does not include a Writer Flatpak bundle. Writer now needs a newer Rust toolchain
  than Flathub provides, so the bundle will return in a later release once Flathub updates its
  toolchain.
- The documentation playground's WebAssembly is optimised for size and built with fat LTO, one
  codegen unit and no symbols. The Brotli-compressed download is 283 KB instead of 413 KB for a
  speed-optimised build. The largest scene the playground accepts runs in about 7 ms instead of 2.5
  ms; the example runs in under a millisecond.
- Releases attach the VS Code extension, a Godot addon and a Unity package, so trying an integration
  no longer means cloning the repository. The Godot addon carries libraries for Linux, macOS and
  Windows on every distribution target; the Unity package covers the same except Linux on Arm.
- The documentation playground keeps its compiler loaded between runs, so running an edited scene no
  longer starts the WebAssembly module again.
- Release builds of `recite` and `recite-lsp` drop their symbols, making them about a quarter
  smaller (31 MB and 24 MB on Linux x86_64), and release candidates now report each binary's size
  and fail one that grows past its recorded ceiling.
- The language server uses UTF-8 positions with editors that offer them, such as Neovim, Helix and
  Zed, instead of converting every position through UTF-16. Completion now opens when you type `->`
  or `file.recite::`, and a colon or `>` anywhere else, such as in prose, opens nothing.
- `recite completions SHELL` prints a completion script for bash, zsh, fish, PowerShell or elvish.
  The Nix package installs them, and release archives include them in a `completions` folder.
- The language server outlines each file, listing blocks with their lines and choices beneath, folds
  blocks, `:if`/`:else`/`:match` branches and long lines and choices, and searches blocks and stable
  IDs across the project from the editor's symbol search.
- `recite prose check --fix` corrects misspellings that have exactly one suggestion and reports the
  findings it leaves; `--dry-run` lists the corrections without writing them.
- `recite-bevy` accepts any Bevy 0.20 patch release from 0.20.1, rather than exactly 0.20.1, so a
  game can take Bevy's fixes without waiting for a Recite release.
- Inside a project, `recite run` and `recite trace` with no asset play the one asset its scenes use,
  and with no `--fixture` the one fixture `[discovery].fixtures` selects. Where there are several,
  they list them and ask for one; outside a project both are still required.
- At the end of a scene, `recite play` offers `r` to play it again from its start block, in both the
  full-screen and line-based players. Piped input still ends at END.
- Prose checking accepts the schema's speaker names and display names as words, so characters no
  longer need copying into a dictionary. `[prose].speaker_names = false` turns this off.
- `recite block rename BLOCK NEW_NAME` renames a block, a beat, with its header and every divert to
  it, as an editor rename does, and where the project's manifest and runtime fixtures name it. It
  refuses a taken, invalid or unchanged name without writing anything, takes `FILE::BLOCK` when
  several files define one, and reports the files it rewrote with `--format structured`.
- Inside a project, `recite coverage` with no asset reports every scene in `recite.project.toml`,
  each from its own start block. An explicit asset keeps today's single report.
- `recite new` also writes a short `README.md` with the commands that assign IDs, rebuild, validate
  and run the project, and says the words are the writers'. A folder's own README is kept.
- `recite new` also compiles the starter scene to `build/main.recitec`, so `recite project
  validate`, `recite run` and `recite coverage` work on a project as soon as it's created.
- Inside a project, `recite compile` with no `--output` rebuilds each scene's asset that
  `recite.project.toml` names, as `recite watch` does once, so the stale-asset help's `recite
  compile` works as written. Outside a project, and for sources or a schema passed to it, `--output`
  is still required, as it is with `--format structured`.

## [0.2.0] - 2026-12-06

The first release, with Writer 0.1.0 beside it as a preview on its own version line. Install the CLI
and language server with the shell or PowerShell installer, Homebrew, winget, Cargo or Nix, as the
[install guide](https://recite.plethu.co.uk/getting-started/install/) describes; the documentation
now lives at <https://recite.plethu.co.uk/>. Writer downloads are unsigned. Contributions are open,
starting from an issue, as [CONTRIBUTING.md](CONTRIBUTING.md) explains.

- `recite new [PATH]` creates a project whose scene plays straight away, with a fixture that runs it
  headlessly. It never overwrites a file. First Scene now starts there.
- The CLI's package is `recite`, so `cargo install recite recite-lsp` installs both programs.
  Release archives and installers are named `recite-<target>` and `recite-installer.sh`/`.ps1`.
- `recite coverage` reports which blocks, lines, choices and branch arms a project's runtime
  fixtures reach, and lists what they never reach. `[discovery].fixtures` globs choose the fixtures,
  and Writer's Coverage sheet runs them from a chosen scene.
- Inside a project, `project validate`, `watch`, `bench`, `id` and `prose check` default to the
  project here, as `validate`, `compile` and `extract` already did. Bare `bench` and `prose check`
  keep paths relative and honour `[discovery].excludes`.
- When `play` asks for an enum condition, it names the variants the match handles, and says when a
  wildcard arm takes any other.
- A missing fixture answer names the `[choices]` keys it accepts. `recite-lsp --version` and
  `--help` answer without an editor.
- Top-level help groups `save` with the building commands and describes `bench`'s target.
- A manifest scene may have a `title`, which Writer's Coverage sheet shows. Writer names beats,
  scenes and speakers by their IDs and files by their paths, instead of making names from IDs.
- A compiled asset whose statement ranges do not form a tree fails to load instead of being read.
- Every `recite` command is one word and each option has one name. `recite project check-fresh` is
  `recite project validate --fresh` and `recite schema check-fresh` is `recite schema check`.
  `--output-format` is `--format` on every command, `play --dialogue-locale` and
  `--dialogue-catalog` are `--locale` and `--catalog`, `watch --save-baseline` is `--baseline` and
  `import --output-dir` is `--output`. Scripts and editor tasks that call the old names fail with an
  unknown-argument error.
- `recite play` takes a project folder, or nothing for the project here: it builds the project in
  memory and starts its first scene, or the one `--scene` names. Passing a `.recite` source file, or
  an asset no scene uses, says so and names the assets the scenes use.
- Language enums have one owner each. `recite_core::ast::EffectMode` replaces `CompiledEffectMode`
  and the runtime's `DialogueEffectMode`; `recite_runtime::DialogueArgument` replaces
  `DialogueEffectArgument`, `ChoiceAvailabilityReasonValue`, `PreviewConditionArgument` and Godot's
  `AdapterValue`; `DialogueArgumentSnapshot` replaces the two identical snapshot argument enums with
  an unchanged serde form. `DialogueArgument` is exhaustive, like the language's closed scalar set,
  so hosts that matched `PreviewConditionArgument` or `AdapterValue` can drop their wildcard arm.
  Effect modes, metadata targets, schema type references, condition return types and metadata
  context selectors gain `Display` and `FromStr` for their canonical spellings.
  `recite_core::lexical` owns the symbol and placeholder name rules, along with `SPEAKER_FIELD`, the
  `speaker` header field name.
- `recite-core` source AST and `recite-parser` lowering remain pre-1.0 APIs: authoring span and
  recovery fields must be built through the published constructors or builders and read through
  their accessors; direct struct literals are not a compatibility promise.
- The C ABI contains Recite's own panics instead of aborting the host: every exported function
  returns `RECITE_STATUS_INTERNAL_FAULT` (ABI 0.9, Unity `ReciteStatus.InternalFault`) with a detail
  message. Asset and catalogue registries recover; after a panic inside a session operation, the
  next session call discards every session and reports the fault, so hosts create sessions again.
- `recite_compiler::compile::CompileRequest` replaces the six `compile_inputs_with_schema`,
  `compile_inputs_to_messagepack[_with_schema]`, `compile_inputs_to_model`,
  `compile_inputs_with_catalogue` and `compile_build_request_to_model` functions: build a request
  from raw inputs and an optional schema, or from a `BuildRequest`, then call `asset`,
  `messagepack`, `model` or `catalogued_model`. `compile_inputs` remains for schema-less assets.
- Public error, event, request and output enums in the core, compiler, config, runtime and Bevy
  crates are `#[non_exhaustive]`; match them with a wildcard arm. `DialogueEvent` stays exhaustive
  because hosts must handle every kind. The
  [Rust API reference](docs-site/src/content/docs/reference/rust-api.md) lists the supported crates.
- Runtime states that used to allow contradictory field combinations are now enums. Snapshot, C ABI
  and Godot wire formats are unchanged.
  - `ChoiceAvailability` is `Available` or `Unavailable(ChoiceUnavailability)`. Read it through
    `is_available()`, `primary_reason()` and `reason_tree()`.
  - Locale providers return a `LocaleTranslation` or `PluralTranslation` that carries its
    `LocaleMatch`, and a plural translation also carries its selected arm.
    `DialoguePluralResolution` has an `outcome` of `Translated` or `EnglishSourceFallback`.
  - Decoding rejects a saved available choice with reasons, and a saved plural resolution with a
    partial match or an arm that contradicts its outcome. The C ABI plural callback rejects the same
    combinations.
  - `ValidationParticipation` reads its completeness from a `SourceRecovery` set keyed by
    `SourceRecoveryClass`, and the LSP file summary reuses it.
- Saves survive dialogue patches. `recite_runtime::resume::resume_session` restores a save against a
  patched asset: it resumes exactly, in an unchanged or text-edited block, or by relocating through
  the save's stable IDs; otherwise it returns a structured fallback that carries the saved block,
  deferred effects and pending blocking effect. Snapshot v1 is corrected to carry the resume anchor,
  block digests and complete effect requests, so development snapshots must be regenerated.
  `snapshot_session` and `encode_session_messagepack` now take the session's asset.
- A restored pending prompt is presented again on the next advance, as a pending blocking effect is
  re-emitted, so engines need not cache prompt presentation in their saves.
- Every adapter restores against the current asset and reports the outcome: Bevy `Restore` takes
  `ResumeOptions` and emits `Resumed` or `ResumeFallback`; Godot results gain `restore_outcome()`
  and `restore_with_options()`; the C ABI adds `recite_session_prepare_resume`,
  `recite_session_resume` and `RECITE_RESUME_LEVEL_*` (ABI 0.8); Unity adds
  `ReciteDialogueService.Resume` and the runner's `ResumeFallback` event. Exact-only restores now
  report a schema change as a save/load incompatibility.
- Saving, restoring, resuming and `analyze_save_impact` return
  `recite_runtime::snapshot::DialogueSessionSnapshotError`. Snapshot format, encode, decode,
  validation and schema failures moved there from `DialogueError`; runtime failures such as a save
  for another asset arrive in its `Runtime` variant. Preview restore failures arrive as
  `PreviewError::SessionSnapshot` instead of `PreviewError::Runtime`. A
  `DialogueError::AssetContentMismatch` names the first differing identity field as an
  `AssetContentDifference` instead of a reason string, so a live session's mismatch message now
  names that field. Adapter error codes are unchanged.
- `recite save impact` classifies every save point of a release against a patched build (`--since` a
  git revision or `--baseline` an asset, `--check` for CI), `recite save inspect` reads a save
  without the game, and `recite watch --save-baseline` reports the same after each rebuild.
- A `:match` nested in another `:match` arm compiles to its own arm table. Previously the outer
  match took the inner match's arms and could run the wrong arm, so assets with nested matches must
  be recompiled.
- Validation rejects a repeated `:case <variant>` arm, which traversal never selects
  (`RECITE_VALIDATE052`), and any arm after `:case _`, including a second wildcard
  (`RECITE_VALIDATE053`): the wildcard must be the last arm. A release containing such arms now
  fails to build under `recite save impact --since` or `recite watch --save-baseline`; the report
  names that revision, and the shipped compiled asset still works as the baseline.
- With a schema, validation checks every `:match` against its scrutinee's enum: a `:case` for an
  undeclared variant is `RECITE_VALIDATE054`, with a suggestion when one is close, and a match
  without `:case _` that leaves declared variants uncovered is `RECITE_VALIDATE055`. The synthetic
  fixture generator now ends its matches with `:case _`. A release built before this check can
  contain such matches; its `recite save impact --since` or `recite watch --save-baseline` build now
  fails and names that revision, so compare against its shipped compiled asset instead.
- First-party diagnostic contracts are typed values in `recite_core::diagnostic_contracts`. A
  producer calls `CONTRACT.error(message, span, arguments)`, and the compiler checks the argument
  names and types. Diagnostic records, codes, presentation IDs and rendered text are unchanged.
  `contract_for` and the other registry lookups now only decode recorded diagnostics. Removed:
  `config_contract_for`, `ImportError::MissingContract`, the `recite_core::project` code constants
  and `recite_prose::codes`. Use each contract's `code()` instead.
