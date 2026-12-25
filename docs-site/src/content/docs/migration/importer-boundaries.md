---
title: Importing a project
description: Preview what carries over from another tool, then write it as a Recite project.
---

`recite import` turns files from Yarn Spinner, Ink, Twine, JSON or CSV into a new Recite project. It
also imports Recite projects [exported as JSON](/migration/exporting-json/#importing-it-again). The
input files are never edited, and nothing that already exists is overwritten.

Run it with no files in the folder that holds your story, and it walks you through the import. It
lists the stories it finds, asks which to bring in, which file the story starts in and, for JSON or
CSV, which column holds what. Each question has a default that Enter accepts. Then it shows what
carries over and asks where to put the project. Nothing is written until that last answer, and
Ctrl+C stops at any question. If you decline, it prints the command that writes the project later,
first offering to save the columns you chose as a mapping file beside the records.

```sh
recite import
```

To script an import, name the files instead. On its own, that shows what each file becomes and
prints the command that writes it; `--output <DIR>` writes the project into a folder that doesn't
exist yet.

```sh
recite import story.twee
recite import story.twee --output story
cd story && recite play
```

The extension names the format: `.yarn`, `.ink`, `.twee` or `.tw`, `.json` and `.csv`. Pass `--from`
for files with another extension. List every file of a story in one run, the one with the opening
scene first. Jumps between the files are resolved, and the dialogue starts at the first file's first
block, or at its `Start` node if it's a Yarn Spinner file.

```sh
recite import intro.yarn market.yarn docks.yarn --output harbour
```

The written project plays and validates straight away:

| Path                  | What it holds                                                         |
| --------------------- | --------------------------------------------------------------------- |
| `recite.project.toml` | One scene, `main`, with where it starts and the speakers it found.    |
| `src/`                | One `.recite` file per input, in the inputs' own folder layout.       |
| `schema.json`         | A copy of `--schema`, or a new one when you import from Yarn Spinner. |
| `game/`               | Code for your game, when you add `--game`.                            |
| `locales/`            | Translations from a project exported as JSON.                         |
| `MIGRATION.md`        | How to convert what's left of a Yarn Spinner script, if anything is.  |
| `original-names.toml` | The original of each block name and ID that changed, if any did.      |
| `build/main.recitec`  | The compiled scene, built when the sources compile.                   |

Once you adopt the project, edit the `.recite` files directly and keep their IDs. Import is a
one-way conversion, not a sync.

<figure class="doc-diagram">
  <figcaption>Import outcomes</figcaption>
  <div class="doc-split">
    <div class="doc-node doc-node-stamp">
      <strong>recite import</strong>
      <span>convert + validate · preview until --output</span>
    </div>
    <svg class="doc-fork" viewBox="0 0 32 120" preserveAspectRatio="none" aria-hidden="true">
      <path d="M 0 60 L 14 60 L 14 18 L 30 18" class="f-teal" />
      <path d="M 0 60 L 30 60" class="f-plum" />
      <path d="M 0 60 L 14 60 L 14 102 L 30 102" class="f-muted" />
    </svg>
    <div class="doc-outcomes">
      <div class="doc-node doc-node-plate">
        <strong>complete · exit 0</strong>
        <span class="d-accent">every construct carried over · --output writes the project</span>
      </div>
      <div class="doc-node doc-node-box">
        <strong>partial · exit 0 to preview</strong>
        <span class="d-plum">skipped, changed or unresolved items · writing also needs --accept-partial</span>
      </div>
      <div class="doc-node">
        <strong>invalid · exit 1</strong>
        <span>bad input, mapping or generated source · never written</span>
      </div>
    </div>
  </div>
</figure>

## Reading the result

Items to review print like any other diagnostic, pointing at the line in your input. Then comes a
line per file saying what it became, the speakers found, and either the exact command that writes
the project or the folder it was written to. `--format structured` returns the whole report as JSON
records instead, including where each generated line came from: a text span, a JSON Pointer, or a
CSV record's row, column and header.

| Code                 | Kind       | Meaning                                                                                                                               |
| -------------------- | ---------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `RECITE_IMPORT001`   | Rejected   | Bad input syntax, an invalid mapping file, or a jump to a block that more than one other file defines.                                |
| `RECITE_IMPORT002`   | Skipped    | Something Recite can't convert. From Yarn Spinner, it's left as a `# TODO:` comment. From Ink and Twine, its whole block is left out. |
| `RECITE_IMPORT003`   | Lossy      | Value normalised during conversion, such as whitespace trimmed from dialogue or choice text.                                          |
| `RECITE_VALIDATE051` | Unresolved | Speaker not declared in `--schema`; kept as written with the closest match suggested.                                                 |

Skipped, lossy and unresolved items make an import partial. Native parser and validator diagnostics
keep their usual codes and point into the generated source. A jump to a block that's left out fails
validation.

## Names and IDs

- Block names are kept when Recite accepts them. Other characters become `_`, so `The Cellar`
  becomes `The_Cellar`. Block names are unique across a project, so a name an earlier block already
  took, or `END`, gets the next free `_2`, `_3` suffix.
- Valid Recite IDs are kept after lowercasing, including Yarn `#line:` tags (a leading `_` is added
  when a tag starts with a digit). If two IDs differ only by case, the second gets a generated one.
- `original-names.toml` lists each block name and ID that changed beside the original. You can still
  match translations and other files that use the old ones.
- Two lines with the same ID are reported.
- Records without an ID get a generated ID derived from the file's path within the inputs' shared
  folder and the record's location, so importing the same files again gives the same IDs wherever
  the checkout is.

Sample inputs live under
[`fixtures/import`](https://github.com/plethu/recite/tree/main/fixtures/import).
