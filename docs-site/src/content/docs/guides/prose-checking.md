---
title: Checking spelling and grammar
description: Check dialogue and choice prose for spelling and grammar in editors and CI, without flagging Recite syntax.
---

Recite checks the prose authors write (the bodies of lines and choices) and leaves headers, stable
IDs, speakers, conditions, effects, diverts and comments alone. Checking runs locally with the
bundled [Harper](https://github.com/automattic/harper) engine: no prose leaves your machine, and no
account, server or network connection is needed. Findings are warnings and never stop `validate` or
`compile`.

## Turn it on for a project

Add a `[prose]` table to `recite.project.toml`:

```toml
[prose]
enabled = true
language = "en-GB"
dictionaries = ["prose-words.txt"]
```

| Key               | Meaning                                                                                        |
| ----------------- | ---------------------------------------------------------------------------------------------- |
| `enabled`         | Editors check prose as you type. Defaults to `false`; `recite prose check` runs regardless.    |
| `language`        | `en-US` (default), `en-GB`, `en-AU`, `en-CA` or `en-IN`.                                       |
| `dictionaries`    | Project-relative word lists, one word per line, `#` for comments. Added words go to the first. |
| `ignore_rules`    | Checker rule names never reported, such as `SentenceCapitalization`.                           |
| `ignore_speakers` | Speakers whose lines are skipped, for characters with intentional nonstandard speech.          |
| `ignore_ids`      | Stable IDs whose prose is skipped; `prefix*` matches a group.                                  |
| `metadata_keys`   | Metadata keys whose quoted values are checked too, such as `caption`.                          |
| `speaker_names`   | Whether the schema's speaker IDs and display names count as words. Defaults to `true`.         |

The schema already names the speakers, so their names pass without a dictionary entry: a speaker
`old_tom` with the display name "Tom Ashby" makes "Tom" and "Ashby" words. Commit the dictionary
with the project so every writer and CI share the other names, places and invented vocabulary.

## What counts as prose

```recite
:: stables default
# Notes for the team are comments and are not checked.
> speaker=maren caption="Horse stamps in the straw" @maren_greet
  [slow]Back already, {name}?[/slow] Half of Dunhollow still owes you
  for the roof repair.

  ? @ask_horses
    Is the grey mare saddled?
    -> saddle_up

:: saddle_up
> speaker=maren @maren_mare
  [She checks the cinch.] Ready by the trough. Tightened the girth twice,
  because she puffs up when she sees the saddle.
-> END
```

The line body and the choice body are checked as sentences, with the wrapped line joined and blank
lines treated as paragraph breaks. Markup tags such as `[slow]` are removed before checking, so the
words around them keep their context, and placeholders such as `{name}` stay opaque: they are never
flagged and never trigger an article or agreement rule. Escapes such as `\{` and `\[` are read as
the brace or bracket itself. Bracketed stage directions such as `[She checks the cinch.]` are
checked as prose. The `caption` value is checked only when `metadata_keys` lists it.

Running `recite prose check` flags `Dunhollow` until it is added to a project dictionary, leaving
the Recite syntax, markup, and `{name}` placeholder alone:

```text
warning[RECITE_PROSE001]: possible spelling mistake 'Dunhollow': Did you mean “Unfollow”? (SpellCheck)
  --> src/stables.recite:4:46
  |
4 |   [slow]Back already, {name}?[/slow] Half of Dunhollow still owes you
  |                                              ^^^^^^^^^

1 warning in 1 file
```

Incomplete lines are checked while you type, even before they have IDs.

## In your editor

The Recite language server publishes prose findings with the codes `RECITE_PROSE001` (spelling),
`RECITE_PROSE002` (grammar and usage) and `RECITE_PROSE003` (style), alongside its other
diagnostics. Quick fixes replace the flagged text with a suggestion or add a word to the project's
first dictionary. Fixes only ever edit the prose itself.

- **VS Code and VSCodium:** findings appear in Problems and quick fixes in the light-bulb menu.
- **Neovim:** findings use `vim.diagnostic`; quick fixes come from `vim.lsp.buf.code_action()`.
- **Zed:** findings appear in the diagnostics panel and code actions menu.

Adding a word edits the dictionary file through your editor. If the editor opens that file instead
of saving it, save it to refresh the findings. Turn off other spell-checking extensions for
`.recite` files, or they will flag syntax again.

## In Writer

When the open project enables `[prose]`, Writer checks the current document in the background. Its
findings are notes rather than problems: the status line counts them apart from document problems,
and beats are not marked for them. The list under the manuscript shows each note in plain wording
with its suggested replacements and, for a spelling note, an option to add the word to the project's
first dictionary. Suggestions that keep every letter of a misspelling come first. A replacement is
one undoable edit; apply or discard a pending draft first. A setup problem, such as an unsupported
language, appears as one warning.

## Fixing from the command line

`recite prose check --fix` corrects the misspellings that have only one suggestion, such as a
doubled letter in "necessary" or a missing one in "tomorrow", and lists each change. Everything else
stays for you to decide: words with several suggestions, and every grammar or style finding, since
those can be a character's voice. Add `--dry-run` to see the changes without writing them. A fix
only ever replaces the word itself, never an ID or markup.

## In CI

```bash
recite prose check dialogue/
recite prose check dialogue/ --format structured
```

`prose check` exits with status 1 when it reports any finding, so a CI job can require clean prose.
Structured output adds byte-exact fixes for automated review tools. Use `recite explain
RECITE_PROSE001` for guidance on a code.

## Limits

- Harper checks English only; other languages report `RECITE_PROSE101`.
- Grammar rules can misread deliberate dialogue. Suppress a rule, a speaker or a range of IDs rather
  than rewriting a character's voice.
- There is no inline suppression for a single sentence, because comments end a prose body.
