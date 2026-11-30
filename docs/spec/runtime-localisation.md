# Runtime and localisation

Part of the [production specification](../recite-production-spec.md). Section numbers remain stable.

## 8. Runtime

### 8.1 Core Requirements

The Rust runtime must be deterministic, side-effect free and testable without engine dependencies.
Session state is serialisable, including while a blocking effect is pending. Malformed content
returns structured errors rather than panicking.

### 8.2 Runtime API

The [runtime API](../../crates/recite-runtime/src/lib.rs) owns concrete types and signatures.
Callers start a session, advance it, select by stable choice ID and acknowledge blocking effects by
request ID. `DialogueSession::try_traverse` commits when its callback returns success after
traversal and output handling; a returned error or unwind restores the prior session, including
append-only histories. Its restricted traversal view permits session inspection and runtime
operations while retained clones stay independent. Section 9 defines locale selection.

### 8.3 Event Model

Events distinguish a line, a prompt with optional line and choices, an immediate or blocking effect,
and an ending with collected deferred effects. Hosts preserve event order and structured values. See
[`DialogueEvent`](../../crates/recite-runtime/src/event.rs).

### 8.4 Line Model

`text` is the resolved localized text.

`source_text` is the selected decoded source form, retained for diagnostics, fallback, tests, and
gettext semantics. For a plural line, the optional `DialoguePlural.singular_source_text` and
`DialoguePlural.plural_source_text` fields are the authored/raw source forms; they are not localized
templates and are not replaced by the selected decoded compatibility form in
`DialogueLine.source_text`.

### 8.5 Choice Model

Core selection uses `ChoiceId`. Adapters may expose index-based APIs for engine ergonomics, but the
core runtime should preserve stable choice identity.

`availability.primary_reason` is present only when an explicit choice-level `reason=...` override
applies. Tooling and adapters may derive compact display reasons from `reason_tree`, but that
presentation choice is outside runtime conformance output. `availability.reason_tree` is present
only for unavailable choices when the compiler and schema can resolve detailed structured reason
data. Available choices have neither a primary reason nor a reason tree: availability is an
`Available` or `Unavailable` value, and decoding rejects contradictory saved availability rather
than requerying the host. A flat display string does not replace this data. The only requery after a
save is a waiting prompt whose block a patch changed in structure (§8.6).

### 8.6 Session State

Session snapshots retain asset identity, traversal position, choices, effects, locale and history
needed for exact resumption. They never contain game state. The runtime's versioned snapshot types
own the field layout; hosts round-trip them as an opaque unit.

A snapshot identifies its position twice. Table indices are valid only for the exact compiled
payload it was saved against. The resume anchor holds the authored block ID, the latest line or
prompt before the position (its landmark) and the signatures of the statements after it, for the
active range and each entered `if` or `match` branch. Signatures cover an effect's mode, function
and arguments, a condition, a match scrutinee or a divert target, never positional IDs. The snapshot
also stores content and structure digests of the saved block, and deferred and pending effect
requests in full, because compiled effect IDs are derived from source positions.

Exact restore (`restore_session`) validates the snapshot before constructing a live session. The
runtime and preview snapshot formats are versioned; both currently use v1. Unknown versions and
missing or mismatched compiled payload fingerprints are rejected, even when asset headers and source
metadata match. The resume anchor and block digests must equal what the restored position derives
from the asset. Saved effect requests and choice history are self-contained: they may come from an
older revision through an earlier resume, so deferred requests need only be deferred, and a pending
request must match the mode, function and arguments of the blocking effect it waits on. Prepared
assets are immutable, so advancing reuses their validated identity. Live session source identity is
bound by start or validated restore. A matching full-payload fingerprint covers that immutable
identity without rescanning source rows; independent equal assets remain equivalent, and snapshot
validation and structured mismatch errors remain unchanged. Saved locales are stored as strings and
restored through `LocaleId`, so a non-canonical spelling such as `en_gb` restores as `en-GB` and a
malformed one rejects the snapshot. This applies to the session locale and to the preview snapshot's
plural provenance. [Serialization compatibility](../serialization-compatibility.md) governs
unpublished snapshots and future format changes.

#### Restoring a save in a patched asset

`resume_session` restores a snapshot against an asset that may be a patched revision of the one it
was saved against. The result is a deterministic function of the snapshot, the asset and the host's
options:

- **Exact:** the payload fingerprint matches; exact restore applies.
- **Unchanged block, text edited or relocated:** the payload differs, the saved block exists by ID
  and every step of the anchor relocates. A landmark is found by line ID, or for a prompt by its
  line or any saved choice ID; the statements after it must match their saved signatures in order,
  with nothing added between them; an entered branch is selected by `then`, `else` or match pattern.
  The level comes from the block digests: equal content, equal structure, or neither.
- **Fallback:** no session. The host receives the saved block ID, whether it still exists, the
  latest landmark, a typed reason, whether the conversation had ended, the saved deferred effects,
  the pending blocking effect, the selected-choice history and the locale. An ended save's fallback
  carries no effects: the end already delivered them. Adapters restore no session for an ended save,
  against any revision, and report `no_active_session_error`. Reasons are `block_removed`,
  `landmark_removed`, `landmark_moved`, `landmark_ambiguous`, `statements_changed`, `branch_removed`
  and `level_refused`.
- **Errors:** unsupported or malformed snapshots and a different asset ID.

Resume never chooses between ambiguous landmarks and never swaps an asset under a live session. A
host bounds the accepted level (exact, unchanged block, text edited, relocated); a save that needs
more falls back with `level_refused`. Schema and compiler changes are reported, not refused.

A resumed pending prompt keeps its saved choice availability when its block changed at most in text,
and is otherwise evaluated again from the patched content on the next advance. Saved deferred
effects are delivered as saved, and a pending blocking effect keeps its saved request and ID. The
trace counter continues from the save.

`analyze_save_impact` saves a session at every reachable host-observable boundary of a baseline
asset (block starts, after lines and immediate effects, at prompts and blocking effects, inside
every branch) and resumes each against a candidate through `resume_session`. `recite save impact`
and `recite watch --save-baseline` render that report.

#### Presenting restored work

After restore, the next advance presents a pending prompt again with its saved availability, as it
re-emits a pending blocking effect. Neither advances the trace counter. Preview sessions keep their
own prompt projection and do not present a restored prompt twice.

#### Save/load while waiting on a blocking effect

If the session is saved while a blocking effect is pending, on resume the runtime re-emits the same
effect with the same `EffectRequestId`. The runtime makes no claim about whether the game-side
operation was partially executed before the save. The game decides whether to fast-forward, replay,
or otherwise reconcile and then calls `acknowledge_effect`. The same ID is re-emitted and requires
the same acknowledgement.

### 8.7 Error Handling

[`DialogueError`](../../crates/recite-runtime/src/error.rs) owns the structured traversal error
variants. Saving, restoring and resuming return
[`DialogueSessionSnapshotError`](../../crates/recite-runtime/src/session_snapshot/error.rs): save
format, encode, decode, validation and schema failures are its own variants, and failures shared
with live sessions, such as a save for another asset, keep their `DialogueError`. Callers branch on
typed fields, not reason text. Malformed project content must not cause a panic.

## 9. Localisation

Dialogue content uses the gettext/POT and PO workflow below. Recite-owned UI text across the
CLI/TUI, Writer, LSP and editor extensions uses the shared
[Fluent resources](../../crates/recite-ui/resources). Stable resource IDs, English source resources,
extraction and completeness checks apply to every client. Generated host projections are allowed
where a manifest or metadata surface cannot consume Fluent; hard-coded UI strings are not another
path. Host-required metadata remains host-owned. Published non-English UI locales require human
authorship and review.

Dialogue localisation is opt-in. Without an explicit dialogue locale, the session and saved locale
remain unset, providers are bypassed and source text is delivered. Localised projects must declare a
default locale and fallback/catalogue policy at the project or fixture boundary. Neither mode may
infer dialogue locale from the host environment; Fluent UI locale never selects dialogue locale.

### 9.1 Requirements

The project must support gettext/POT workflows as a first-class path.

The standalone GUI must provide gettext PO catalogue editing as the required v1 editable
dialogue-catalogue path. It must preserve comments, context, unknown fields, stable IDs,
placeholders, and markup, and write changes through safe atomic replacement. Other catalogue formats
are explicitly read-only or import/export-only in v1; they must not be presented as editable
authoring surfaces. PO editing must remain separate from the Fluent resource contract for
Recite-owned UI text.

Atomic PO batches combine field edits and final fuzzy flags against the original document ranges,
then validate the complete final source before adopting it. Reviewed translations retain full
placeholder and markup validation; fuzzy entries retain their existing incomplete-draft tolerance.
Duplicate field or review updates are rejected. Untouched source bytes remain unchanged.

The current lossless PO editor retains its source representation. The bounded `polib` 0.3.0 and
`rspolib` 0.1.2 writer probes normalized untouched catalogues, so they do not replace that owner.
Reevaluate a dependency when it provides source-preserving edits and ranges, rather than maintaining
both its parser and our lossless representation. CLDR plural categories also do not replace
gettext's positional `Plural-Forms` expressions or their bounded validation.

Lines, choices, availability reasons, presentation labels, speaker display names and optional
schema-defined localisable metadata require stable IDs, source text and locations, translator
comments, and block/scene context where available.

### 9.2 POT Extraction

The CLI must emit POT files. The compiler extracts and validates entries; `recite-core::po` owns POT
values and serialization alongside lossless PO editing, so both use the same gettext escaping rules.

For dialogue lines and choices:

```po
#. file: Dialogue/hazel_rhea/small_talk.recite
#. block: small_talk_start
#. speaker: rhea
msgctxt "small_talk_001"
msgid "Oh, hey! Didn't expect to see you here."
msgstr ""
```

Schema text uses separate gettext contexts:

| Text                         | `msgctxt`                          |
| ---------------------------- | ---------------------------------- |
| Speaker display name         | `dialogue_speaker:<speaker_id>`    |
| Availability reason template | `availability_reason:<reason_id>`  |
| Presentation label template  | `presentation_label:<template_id>` |

Availability reason placeholders follow the same placeholder syntax as line interpolation (§5.10).
Translation validation must reject missing, renamed, or extra placeholders relative to the source
template. Runtime reason localisation first resolves the template by `availability_reason:<id>`,
then renders the template with the structured `AvailabilityReasonArg` values recorded on the reason
leaf. `localized_text` on a reason leaf is the rendered display string; the localized template and
source template remain available through the reason ID and `template_source_text` for trace/debug
output.

Projection label placeholders follow the same placeholder syntax and validation rules as
availability reason placeholders. Runtime or adapter projection first resolves the template by
`presentation_label:<id>`, then renders it with the structured fields declared by the projector
output. Cross-adapter conformance output must preserve the template ID, source template, localized
text when resolved, and bound structured fields.

Reason parameters with registry-backed IDs render as stable symbols in v1. Localized display names
for registry values require a future self-contained compiled/localisation contract and must not be
fetched from game code or adapter registries during traversal.

### 9.3 Locale Provider

The [locale provider](../../crates/recite-runtime/src/locale.rs) receives stable ID and source text:
gettext lookup must match both `msgctxt` and `msgid`. The caller supplies the optional variant
(§9.5).

### 9.4 Fallback

If no translation is found for the requested locale, the locale provider must attempt broader
locales via BCP-47 region truncation before falling back to source text. Example: a lookup for
`pt-BR` falls back to `pt`, then to `msgid`.

The chain is the responsibility of the locale provider implementation. The spec requires:

- The terminal fallback is always the source text (`msgid`, or for plural lines `msgid` /
  `msgid_plural` selected by the English rule `n == 1`).
- Each step in the chain — including the terminal source fallback — must be observable in
  diagnostics or trace mode so missing translations and unintended fallbacks can be caught in tests.
- Fallback resolution must be deterministic for a given `(id, source, locale, variant, count)`
  tuple.

[`LocaleId`](../../crates/recite-core/src/locale_id.rs) owns both rules. Constructing one
canonicalises a well-formed BCP-47 tag (`fr_ca` becomes `fr-CA`) and rejects anything else, and
`LocaleId::fallback_chain` yields the truncation order. Runtime, adapter and provider types hold a
`LocaleId`; only wire and C ABI encodings carry the locale as a string, and they parse it on entry.

The runtime never invents broader locales beyond BCP-47 truncation. Cross-locale fallback (e.g.,
`nb` → `nn`) is the caller's job, configured outside the provider.

### 9.5 Grammatical Variants

IDs may support variant suffixes:

```text
small_talk_001&formal
small_talk_001
```

The caller explicitly selects the grammatical or register variant; the runtime never infers one.
Lookup tries `id&variant` through the locale fallback chain, then the base `id` through that chain,
then source text. Gettext `msgctxt` contains the full suffixed ID. Plural counts (§9.7) are a
separate axis, selected by the locale's validated gettext rule.

### 9.6 Inline Markup in Translation

Translation validation must be able to detect:

- missing required inline tags;
- invalid new tags;
- unbalanced tags;
- changed tag attributes where schema forbids changes.

The runtime should not parse translated markup unless configured to validate in debug/test mode.

### 9.7 Plural Forms

Plural lines (§5.11) extract to standard gettext plural entries:

```po
#. file: Dialogue/town/inventory.recite
#. block: post_courier
#. speaker: narrator
msgctxt "letters_001"
msgid "You have one letter."
msgid_plural "You have {count} letters."
msgstr[0] ""
msgstr[1] ""
```

POT is a locale-neutral template: plural entries always contain exactly two empty `msgstr` arms for
extraction and deliberately do not contain a `Plural-Forms` header. A translated PO catalogue must
carry its own validated locale header and the number of arms declared there. Editing a POT and
loading the resulting translated PO are separate operations; the latter cannot borrow plural
metadata from another catalogue or from the source language.

The locale provider exposes structured plural resolution alongside singular lookup.

`PluralResolution` carries deterministic candidate attempts and an optional translation. A
translation holds the translated template, the provider-selected arm and, when the provider reports
it, the matched locale, context and source key; none of these exist without a translated template.
An attempt records its candidate locale, context, source key, arm selected by that candidate's
validated header, and outcome. Ordinary lookups report the same optional translation and match.

Lookup priority for plurals mirrors §9.5:

1. `id&variant` plural entry matching the locale's validated gettext rule for `count`;
2. `id` plural entry matching the locale's validated gettext rule for `count`;
3. source singular (if `count == 1`) or source plural (otherwise).

The fallback chain in §9.4 applies between steps 1 and 2 and between step 2 and step 3.

Plural translation validation must additionally detect:

- missing required `msgstr[N]` arms for the locale's declared `nplurals`;
- placeholder mismatch between any `msgstr[N]` and the corresponding source form;
- locales missing the `Plural-Forms` header in their `.po`.

The provider and catalogue loader share one bounded gettext expression parser and evaluator. A
catalogue's validated `Plural-Forms` expression is the only source of locale-specific arm selection;
clients do not embed separate locale-specific evaluators.

### 9.8 Catalogue Review

A source refresh updates a PO catalogue from the current extracted template without guessing. It
matches records by exact `msgctxt`; a variant context follows its base. New entries are appended
untranslated, entries removed from source become `#~` obsolete, and extractor-owned `#.` and `#:`
comments are replaced. A record whose `msgid` or `msgid_plural` changed keeps its translation, gains
the gettext `fuzzy` flag and records the previous source as `#|` values. Translator comments, other
flags and unknown fields are preserved. Ambiguous contexts and singular/plural shape changes fail
without writing. A changed speaker or other extracted comment updates the comment only; it does not
put the translation up for review. A refresh may keep named contexts: a kept record stays exactly as
it is and a kept new entry is not added, so the next refresh offers both again.

`recite-core::po` owns the review state of a saved record, shared by Writer and headless checks:

| State            | Saved record                                                        |
| ---------------- | ------------------------------------------------------------------- |
| `untranslated`   | A singular record has no translation, or a translated form is blank |
| `source_changed` | `fuzzy` with recorded previous source                               |
| `needs_review`   | `fuzzy` without recorded previous source                            |
| `reviewed`       | Every form translated and not `fuzzy`                               |

Headless status reports these states for the catalogue as a refresh would leave it, plus `missing`
for entries the catalogue does not have yet, and whether a refresh is pending. A successful refresh
is not editorial approval: only a person clears `fuzzy`, and a runtime falls back to source text for
a record whose `msgid` no longer matches. Writer adds unsaved-draft states on top of the shared
ones.

### 9.9 Recording Handoffs

Recording state is production information about authored lines, kept outside compiled assets and
runtime data. It never changes compiled semantics, and a recorded take is not editorial approval.

A recording item is one compiled line, identified by its stable ID, in one recording language: the
source language or a dialogue locale with a catalogue. Choices are not recording items in v1. Each
item carries its block, source location, speaker (the line's speaker or its block's default), the
values of the project's direction keys, its source text and, for a locale, the reviewed translation
from that locale's catalogue. An item whose translation is missing, untranslated or still `fuzzy` is
`not_ready`; Recite never hands off a translation a person has not reviewed.

The project names its direction keys, the line metadata that directs a performance, in
`recite.project.toml`:

```toml
[recording]
direction = ["tone", "camera"]
```

An item's revision is `r1-` followed by the first 16 lowercase hexadecimal digits of the BLAKE3 hash
of its canonical JSON identity: the text forms being recorded, the speaker ID or `null`, and the
direction key and value pairs in declared key order. Rewording, retranslating, changing the speaker
or changing a direction value changes the revision; other metadata, comments and moves do not.
Speaker and direction changes therefore require recording review without putting translations up for
review (§9.8).

Recording state lives in one sidecar per language, `recording/source.toml` or
`recording/<locale>.toml`, keyed by stable ID:

```toml
format_version = 1
locale = "fr"

[items.deck_crossing]
status = "recorded"
revision = "r1-0123456789abcdef"

[[items.deck_crossing.takes]]
reference = "audio/fr/deck_crossing_01.wav"
revision = "r1-0123456789abcdef"
handoff = "fr-session-1"
by = "Studio A"
date = "2026-11-11"
```

The stored `status` is `recorded`, `approved` or `unvoiced`; a person sets `approved` and `unvoiced`
by editing the sidecar. Takes keep the revision they were recorded against and are never deleted by
Recite, so old provenance stays inspectable after the line changes. Reports derive each item's
state:

| State       | Meaning                                                      |
| ----------- | ------------------------------------------------------------ |
| `not_ready` | A locale item has no reviewed translation yet                |
| `to_record` | Ready, with no sidecar entry                                 |
| `recorded`  | Recorded against the current revision                        |
| `approved`  | Approved against the current revision                        |
| `unvoiced`  | Explicitly not voiced                                        |
| `stale`     | Recorded or approved against an older revision; needs review |
| `obsolete`  | The sidecar names an ID the source no longer has             |

A handoff exports selected ready items as rows with `id`, `locale`, `block`, `file`, `line`,
`speaker`, `direction`, `source_text`, `text`, `revision` and `state`, plus empty `take`, `by`,
`date` and `note` columns for the collaborator to fill in. The row model is shared; CSV (RFC 4180,
UTF-8, header row) and JSON are its first formats, and both are deterministic. An export shows what
would leave the project and writes only to an explicit output.

An import reads returned rows that carry a `take` reference and validates every row before applying
any. Unknown IDs, a locale other than the import's, duplicate takes within the file, a row revision
that no longer matches the current item, an item that is not ready, and a relative take reference
that does not exist under the project root are itemized refusals; nothing is applied by guessing,
and a file with any refusal applies nothing. Applying records the take with its revision and handoff
provenance and sets the item `recorded` at that revision. Reimporting the same file adds nothing: a
take is identified by its reference.
