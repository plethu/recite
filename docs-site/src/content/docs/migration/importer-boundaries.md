---
title: Importing a project
description: Preview what carries over from another tool, then write it as a Recite project.
---

`recite import` turns files from Yarn Spinner, Ink, Twine, JSON or CSV into a new Recite project. It
also imports Recite projects [exported as JSON](/migration/exporting-json/#importing-it-again). For
[articy:draft X](/migration/articy/), use `recite import --from articy path/to/manifest.json` to
distinguish its packages from other JSON files. The input files are never edited, and nothing that
already exists is overwritten.

Run it with no files in the folder that holds your story, and it walks you through the import. It
lists the stories it finds, asks which to bring in, which file the story starts in and, for JSON or
CSV, which column holds what. Each question has a default that Enter accepts. Then it shows what
carries over and asks where to put the project. Nothing is written until that last answer, and
Ctrl+C stops at any question. If you decline, it prints the command that writes the project later,
first offering to save the columns you chose as a mapping file beside the records.

```sh
recite import
```

To script an import, name the story's folder or files instead. On its own, that shows what each file
becomes and prints the command that writes the project. Add `--output <DIR>` to write it into a
folder that doesn't exist yet.

```sh
recite import story.twee
recite import story.twee --output story
```

The extension names the format: `.yarn`, `.ink`, `.twee` or `.tw`, `.json` and `.csv`. Pass `--from`
for files with another extension, or when a folder contains stories from two tools.

Jumps between files only work if you import the files together. You can name:

- a folder, for every file in it and its subfolders
- an Ink file, for that file and each one it includes
- a `.yarnproject` file, for a Yarn Spinner project's scripts and translations
- each file yourself, starting with the one the story opens in

```sh
recite import story --output harbour
recite import intro.yarn market.yarn docks.yarn --output harbour
```

A Yarn Spinner story starts at its `Start` node. An Ink or Twine story starts where it did before.
Otherwise, the dialogue starts at the first file's first block.

The preview says whether the converted dialogue can play or the sources need repair. A playable
partial import still has changes to review. A repair import saves recoverable sources. Fix the
reported issues in the sources or schema, follow `MIGRATION.md` if present, and run `recite compile`
and `recite project validate` in the new folder before playing. If you correct an undeclared
speaker’s name, check its uses in both the dialogue and the scene participants in
`recite.project.toml`.

The new folder can contain the following files.

| Path                  | What it holds                                                       |
| --------------------- | ------------------------------------------------------------------- |
| `recite.project.toml` | One scene, `main`, with where it starts and the speakers it found.  |
| `src/`                | One `.recite` file per input, in the inputs' own folder layout.     |
| `schema.json`         | A copy of `--schema`, or a new one from Ink, Twine or Yarn Spinner. |
| `game/`               | Code for your game, when you add `--game`.                          |
| `locales/`            | Translations from Yarn Spinner or a project exported as JSON.       |
| `MIGRATION.md`        | How to convert the passages that Recite couldn't.                   |
| `original-names.toml` | The original of each block name and ID that changed, if any did.    |
| `build/main.recitec`  | The compiled scene, built when the sources compile.                 |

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
CSV record's row, column and header. Import results may also include a `data.readiness` value of
`playable` or `needs_repair` alongside the report. The report status still describes whether the
conversion is complete, partial or invalid. Earlier producers may omit readiness.

| Code                 | Kind       | Meaning                                                                                                |
| -------------------- | ---------- | ------------------------------------------------------------------------------------------------------ |
| `RECITE_IMPORT001`   | Rejected   | Bad input syntax, an invalid mapping file, or a jump to a block that more than one other file defines. |
| `RECITE_IMPORT002`   | Skipped    | Something Recite can't convert. From Ink, Twine and Yarn Spinner, it's left as a `# TODO:` comment.    |
| `RECITE_IMPORT003`   | Lossy      | Value normalised during conversion, such as whitespace trimmed from dialogue or choice text.           |
| `RECITE_VALIDATE051` | Unresolved | Speaker not declared in `--schema`; kept as written with the closest match suggested.                  |

Skipped, lossy and unresolved items make an import partial. Native parser and validator diagnostics
keep their usual codes and point into the generated source. A jump to a block that's left out fails
validation.

## Game code

When you import from Ink, Twine or Yarn Spinner, add `--game unity`, `godot` or `typescript` to get
code for your game. In Unity, it looks like this.

With `--game`, you get a `DialogueState` class for your variables and their conditions and effects.
Your own functions, commands and macros, such as `<<give_loaf>>` or Ink's `~ give_loaf()`, each get
a class in `game/Handlers` for you to fill in:

```csharp title="game/Handlers/GiveLoafHandler.cs"
public sealed class GiveLoafHandler : IDialogueHandler
{
    private readonly Inventory inventory;

    public GiveLoafHandler(Inventory inventory) => this.inventory = inventory;

    public void Handle(DialogueCalls.GiveLoafEffect effect, ReciteAck ack)
    {
        inventory.Add("loaf");
        ack.Complete();
    }

    public void Attach(ReciteDialogueRunner runner) =>
        runner.AddEffect<DialogueCalls.GiveLoafEffect>(Handle);
}
```

Attach them all before you start the dialogue:

```csharp
var state = new DialogueState();
var handlers = new IDialogueHandler[] { state, new GiveLoafHandler(inventory) };
foreach (var handler in handlers) handler.Attach(runner);
runner.StartDialogue();
```

- You can play the dialogue before you finish the handlers. Unfinished ones log a warning.
- Call `UpdateText` when your game changes a variable that the dialogue shows.
- A dialogue save doesn't include these variables. Store them in your game's own save.

You can edit these files freely. Recite only writes them once.

## Names and IDs

- Block names are kept when Recite accepts them. Other characters become `_`, so `The Cellar`
  becomes `The_Cellar`. Block names are unique across a project, so a name an earlier block already
  took, or `END`, gets the next free `_2`, `_3` suffix.
- Valid Recite IDs are kept after lowercasing, including Yarn's `#line:` tags and Ink's `#id:` tags
  (a leading `_` is added when a tag starts with a digit). If two IDs differ only by case, the
  second gets a generated one.
- `original-names.toml` lists each block name and ID that changed beside the original. You can still
  match translations and other files that use the old ones.
- Two lines with the same ID are reported.
- Records without an ID get a generated ID derived from the file's path within the inputs' shared
  folder and the record's location, so importing the same files again gives the same IDs wherever
  the checkout is.

Sample inputs live under
[`fixtures/import`](https://github.com/plethu/recite/tree/main/fixtures/import).
