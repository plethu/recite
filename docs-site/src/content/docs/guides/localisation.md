---
title: Localising dialogue
description: Extract stable gettext contexts, manage PO catalogues, record voice takes, and test locales.
---

Start with the [complete CLI workflow](/examples/headless-cli/). Stable `@` IDs identify lines and
choices independently of their wording; keep those IDs when revising prose so translations stay
attached.

## Extract and refresh catalogues

```sh
recite extract src --schema schema/realistic.schema.json -o dialogue.pot
```

The POT template carries source text, stable `msgctxt` IDs, and source file/line references. List a
project's catalogues under `[discovery].catalogs` in `recite.project.toml`, then check and update
them as scripts evolve:

```sh
recite catalog status
recite catalog refresh
```

- `status` lists missing, untranslated, and `source changed` entries.
- `refresh` adds new entries, keeps existing translations, and marks reworded entries fuzzy with the
  previous source text recorded so translators can see what changed.
- Only a person clears fuzzy/review status. In CI, `recite catalog status --check` fails until every
  entry is translated and reviewed.

Any standard gettext tool works alongside Recite as long as it preserves `msgctxt`. Recite Writer
also edits PO catalogues in place while preserving comments, contexts, and unknown fields.

## Test locales headlessly and interactively

Select a locale and catalogue in a runtime fixture:

```toml title="runtime-fixture.toml"
[dialogue]
locale = "en-US"
[dialogue.catalogs]
en-US = ["locales/en-US.po"]
```

Catalogue paths are relative to the fixture. Run or trace the compiled scene to check translated
output and fallback decisions:

```sh
recite run build/dialogue.recitec --block arrival --fixture runtime-fixture.toml
recite trace build/dialogue.recitec --block arrival --fixture runtime-fixture.toml
```

For interactive CLI preview, pass `--locale` and `--catalog` directly (interactive play prompts you
at each branch rather than reading a fixture):

```sh
recite play build/dialogue.recitec --block arrival --ui plain \
  --locale en-US --catalog en-US=locales/en-US.po
```

Preserve markup tags, interpolation placeholder names, and gettext plural arm counts when
translating—Recite rejects malformed catalogues rather than displaying broken substitutions. Each
[engine adapter](/adapters/) guide covers loading catalogues in-game.

## Recording voice

Name the line metadata keys that direct voice performance in `recite.project.toml`:

```toml title="recite.project.toml"
[recording]
direction = ["tone"]
```

Then export a studio script, have the studio fill in takes, and import them back:

```sh
recite recording status --locale fr
recite recording export --locale fr --handoff fr-session-1 --output fr-session-1.csv
recite recording import fr-session-1.csv --locale fr --apply
```

The exported CSV opens in any spreadsheet. The studio fills in the `take` column with each audio
file's path or URL (and optionally `by`, `date`, and `note`). Before writing `recording/fr.toml`,
Recite validates every row—stopping on a line reworded since handoff, a missing audio file, or a
mistyped ID rather than guessing. Leave out `--locale` to record the source language. Only reviewed
translations are handed off.

### What triggers review vs. re-recording

| Change made                                                | Translation needs review?        | Voice recording marked stale? |
| ---------------------------------------------------------- | -------------------------------- | ----------------------------- |
| **Line wording edited**                                    | Yes (`source changed` / fuzzy)   | Yes                           |
| **Speaker changed**                                        | No                               | Yes                           |
| **`[recording].direction` metadata changed** (e.g. `tone`) | No (doesn't trouble translators) | Yes                           |
| **Other presentation metadata changed**                    | No                               | No                            |

## Dialogue in other scripts

Recite stores dialogue as UTF-8 and leaves text shaping to the host, so any script your game can
render works in source, catalogues, and the runtime. This site bundles Latin, Cyrillic, and Greek
faces; other scripts use your system fonts.

<div class="script-samples">
  <p lang="ru">Если ты насчёт передатчика — возьми номерок.</p>
  <p lang="el">Αν ήρθες για τον πομπό, πάρε αριθμό.</p>
  <p lang="ja">送信機のことなら、番号札を取ってください。</p>
  <p lang="zh-Hans">如果你是为了发射机来的，请先取号。</p>
  <p lang="ko">송신기 때문에 왔다면 번호표를 뽑으세요.</p>
  <p lang="ar" dir="rtl">إذا جئت بخصوص جهاز الإرسال، فخذ رقماً.</p>
  <p lang="he" dir="rtl">אם באת בגלל המשדר, קח מספר.</p>
  <p lang="hi">अगर आप ट्रांसमीटर के बारे में आए हैं, तो नंबर ले लीजिए।</p>
  <p lang="th">ถ้าคุณมาเรื่องเครื่องส่งสัญญาณ กรุณารับบัตรคิว</p>
</div>
