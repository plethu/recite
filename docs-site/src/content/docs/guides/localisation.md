---
title: Localising dialogue
description: Extract stable gettext contexts, manage PO catalogues, record voice takes, and test locales.
---

Stable `@` IDs identify lines and choices independently of their wording. Keep those IDs when
revising prose so translations stay attached. For a larger multi-scene project with a schema and
catalogue already wired up, see the [complete CLI workflow](/examples/headless-cli/).

## Extract and refresh catalogues

Take a spaceport customs scene whose greeting includes a `{name}` placeholder:

```recite title="src/customs.recite"
:: desk default speaker=agent

> tone=dry @greet_passenger
  Welcome to Bay Nine, {name}. Declare any live cargo before the scanner does it for you.

? @declare_nothing
  Just my toolkit.
  -> END
```

Extract a gettext POT template from the source:

```sh
recite extract src/customs.recite -o dialogue.pot
```

```text title="dialogue.pot"
#. file: src/customs.recite
#. block: desk
#. speaker: agent
#: src/customs.recite:4:3
msgctxt "greet_passenger"
msgid "Welcome to Bay Nine, {name}. Declare any live cargo before the scanner does it for you."
msgstr ""

#. file: src/customs.recite
#. block: desk
#. choice
#: src/customs.recite:7:3
msgctxt "declare_nothing"
msgid "Just my toolkit."
msgstr ""
```

The POT template carries source text, stable `msgctxt` IDs, and source file, block, and speaker
comments. A reply the player chooses is marked `choice` instead of a speaker, so it isn't read in
the agent's voice. Translators fill in `msgstr` in each locale's PO catalogue, keeping the `msgctxt`
ID and placeholder names intact:

```text title="locales/fr.po"
msgid ""
msgstr ""
"Language: fr\n"

msgctxt "greet_passenger"
msgid "Welcome to Bay Nine, {name}. Declare any live cargo before the scanner does it for you."
msgstr "Bienvenue en baie neuf, {name}. Déclarez toute cargaison vivante avant que le scanner ne s'en charge."

msgctxt "declare_nothing"
msgid "Just my toolkit."
msgstr "Juste ma boîte à outils."
```

List a project's catalogues under `[discovery].catalogs` in `recite.project.toml`, then check and
update them as scripts evolve:

```sh
recite catalog status
recite catalog refresh
```

- `status` lists missing, untranslated, and `source changed` entries.
- `refresh` adds new entries, keeps existing translations, and marks reworded entries fuzzy with the
  previous source text recorded so translators can see what changed.
- Only a person clears fuzzy/review status. In CI, `recite catalog status --check` fails until every
  entry is translated and reviewed.

As you write, Writer and the language server mark each block with text that is untranslated in these
catalogues or translated from earlier wording.

For instance, if you shorten `@greet_passenger` to `...before the scanner finds it.` and run `recite
catalog refresh`, Recite keeps the existing French translation attached to `greet_passenger` and
marks it for review:

```text title="locales/fr.po (after refresh)"
#. file: src/customs.recite
#. block: desk
#. speaker: agent
#: src/customs.recite:4:3
#, fuzzy
#| msgid "Welcome to Bay Nine, {name}. Declare any live cargo before the scanner does it for you."
msgctxt "greet_passenger"
msgid "Welcome to Bay Nine, {name}. Declare any live cargo before the scanner finds it."
msgstr "Bienvenue en baie neuf, {name}. Déclarez toute cargaison vivante avant que le scanner ne s'en charge."
```

Any standard gettext tool works alongside Recite as long as it preserves `msgctxt`. Recite Writer
also edits PO catalogues in place while preserving comments, contexts, and unknown fields.

## Test locales headlessly and interactively

Select a locale, catalogue, and placeholder values in a runtime fixture:

```toml title="tests/customs-fr.toml"
[dialogue]
locale = "fr"
choices = ["declare_nothing"]
[dialogue.catalogs]
fr = ["../locales/fr.po"]

[interpolation_values]
name = { string = "Sora" }
```

Catalogue paths are relative to the fixture. Run or trace the compiled scene to check translated
output and fallback decisions:

```sh
recite run build/dialogue.recitec --block desk --fixture tests/customs-fr.toml
recite trace build/dialogue.recitec --block desk --fixture tests/customs-fr.toml
```

```text
AGENT      Bienvenue en baie neuf, Sora. Déclarez toute cargaison vivante avant que le scanner ne s'en charge.  greet_passenger
choose
     >  1  Juste ma boîte à outils.  declare_nothing
end        end of the conversation
```

For interactive CLI preview, pass `--locale` and `--catalog` directly (interactive play prompts you
at each branch rather than reading a fixture):

```sh
recite play build/dialogue.recitec --block desk --ui plain \
  --locale fr --catalog fr=locales/fr.po
```

Preserve markup tags, interpolation placeholder names, and gettext plural arm counts when
translating—Recite rejects malformed catalogues rather than displaying broken substitutions. Each
[engine adapter](/adapters/) guide covers loading catalogues in-game.

If a language uses one plural form for several counts, include the count in it. Russian's first form
is for 1, 21 and 31, so write `{n} хлеб`, not `один хлеб`.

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
  <p lang="ru">Три серебряных за карту, и без возврата, если заблудишься.</p>
  <p lang="el">Τρία ασημένια για τον χάρτη, και χωρίς επιστροφή αν χαθείς.</p>
  <p lang="ja">地図は銀貨三枚だ。道に迷っても払い戻しはしないぞ。</p>
  <p lang="zh-Hans">地图三枚银币，迷路了概不退款。</p>
  <p lang="ko">지도는 은화 세 닢이고, 길을 잃어도 환불은 없습니다.</p>
  <p lang="ar" dir="rtl">ثلاث قطع فضية مقابل الخريطة، ولا استرداد إذا ضللت الطريق.</p>
  <p lang="he" dir="rtl">שלושה מטבעות כסף על המפה, ואין החזר אם תלך לאיבוד.</p>
  <p lang="hi">नक्शे के तीन चाँदी के सिक्के, और रास्ता भटके तो पैसे वापस नहीं।</p>
  <p lang="th">แผนที่ราคาสามเหรียญเงิน หลงทางแล้วไม่คืนเงินนะ</p>
</div>
