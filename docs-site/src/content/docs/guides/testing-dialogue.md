---
title: Testing dialogue
description: Verify source, conditions, effects, coverage, and saves in CI without opening the game.
---

Recite lets you catch broken dialogue before anyone launches the engine. A runtime fixture supplies
the condition values, choice IDs, and blocking-effect acknowledgements for a headless run:

```toml title="tests/arrival.toml"
[dialogue]
locale = "en-US"
[dialogue.catalogs]
en-US = ["locales/en-US.po"]

[conditions]
"has_item(cipher_key)" = true
"quest_stage(missing_train)" = { enum = "contested" }

[choices]
"ffee6p8" = "wpgvzx4"

[effects]
auto_ack_blocking = true
```

Use choice IDs rather than display text so rewording a line never breaks a fixture. If a fixture is
missing a condition or choice along the path, `recite run` and `recite trace` fail and name the
missing key instead of guessing.

## Validate, run, and trace

```sh
recite validate src --schema schema/game.schema.json
recite compile src --schema schema/game.schema.json -o build/dialogue.recitec
recite run build/dialogue.recitec --block arrival --fixture tests/arrival.toml
recite trace build/dialogue.recitec --block arrival --fixture tests/arrival.toml
recite project validate --fresh .
```

`recite trace` writes structured records for lines, choices, metadata, effect order, and
termination. Snapshot or assert on structured JSON (`--format json`) rather than terminal layout,
and add separate fixtures for branches that exercise materially different game states.

## Branch coverage

Configure your fixture globs once in `recite.project.toml`:

```toml title="recite.project.toml"
[discovery]
fixtures = ["tests/*.toml"]
```

Then run `recite coverage` to list every block, line, choice, and branch arm that no fixture
reached:

```sh
recite coverage build/dialogue.recitec
recite coverage build/dialogue.recitec --require tests/required-paths.txt
```

Coverage measures only the paths exercised by your fixtures; an unreached line may still be
reachable under other game conditions. Pass `--require` with a list of must-cover IDs or blocks so
CI fails if a refactor drops coverage of a critical path.

## Save compatibility

Test save/load both statically and in your engine adapter:

- Run `recite save impact --since <last-release> --check .` in CI to verify every save point in the
  edited dialogue either resumes deterministically or is explicitly allowed to fall back. See
  [Patching a shipped game](/guides/patching-saves/).
- In your engine tests, save at a choice prompt and at a blocking effect, restore against the
  compiled asset, and verify that the pending prompt or blocking effect ID is re-emitted cleanly.

## Wiring CI for your project

A typical game CI job runs the full check against a pinned `recite` CLI version:

```sh
recite validate src --schema schema/game.schema.json
recite id check src --since v1.0.0
recite compile src --schema schema/game.schema.json -o build/dialogue.recitec
recite project validate --fresh .
recite catalog status --check
recite coverage build/dialogue.recitec --require tests/required-paths.txt
recite save impact --since v1.0.0 --check .
```

Add `--format structured` on any command whose diagnostics your CI parses as JSON. See
[Working as a team](/guides/team-workflow/) for multi-branch merge checks and schema drift gates.
