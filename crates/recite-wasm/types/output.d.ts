// Generated from recite-adapter's host output model by `cargo test -p recite-wasm`.

export type AvailabilityReason = { id: string, source_text: string, text: string, origin?: ReasonOrigin, args: Array<ReasonArgument>, };

export type Choice = { id: string, source_text: string, text: string, metadata: Array<Metadata>, echo: ChoiceEcho, availability: ChoiceAvailability, };

export type ChoiceAvailability = { is_available: boolean, primary_reason: AvailabilityReason | null, reason_tree: ReasonTree | null, };

export type ChoiceEcho = { kind: string, explicit_line_id: string | null, };

export type DialogueCall = { function: string, args: Array<TaggedValue>, };

export type DialogueCalls = { effects: Array<DialogueCall>, conditions: Array<DialogueCall>, };

export type Effect = { id: string, mode: string, function: string, args: Array<TaggedValue>, source_file: string, source_line: number, source_col: number, };

export type Landmark = { kind: string, line: string | null, choices: Array<string>, };

export type Line = { id: string, source_text: string, text: string, speaker: string | null, metadata: Array<Metadata>, plural?: Plural, };

export type Metadata = { key: string, value: MetadataValue, };

export type MetadataValue = { "kind": "string", value: string, } | { "kind": "integer", value: number, } | { "kind": "float", value: number, } | { "kind": "boolean", value: boolean, } | { "kind": "array", values: Array<Scalar>, };

export type OutputBatch = { batch_format_version: number, events: Array<OutputEvent>, };

export type OutputEvent = { "kind": "line" } & Line | { "kind": "prompt", line: Line | null, choices: Array<Choice>, } | { "kind": "effect" } & Effect | { "kind": "end", deferred_effects: Array<Effect>, };

export type Plural = { singular_source_text: string, plural_source_text: string, count: number, selected_arm: number, resolution: PluralResolution, };

export type PluralAttempt = { locale: string, context: string, key: string, selected_arm: number | null, outcome: string, };

export type PluralResolution = { attempts: Array<PluralAttempt>, matched_locale: string | null, matched_context: string | null, matched_key: string | null, matched_arm: number | null, source_fallback_arm: number | null, outcome: string, };

export type ReasonArgument = { name: string, value: TaggedValue, };

export type ReasonOrigin = { "kind": "condition_call", function: string, args: Array<TaggedValue>, } | { "kind": "requirement_expression", source_text: string, };

export type ReasonTree = { "kind": "all", children: Array<ReasonTree>, } | { "kind": "any", children: Array<ReasonTree>, } | { "kind": "reason" } & AvailabilityReason | { "kind": "requirement_source_text", text: string, };

export type ReloadReport = { "outcome": "unchanged", report_format_version: number, } | { "outcome": "reloaded", report_format_version: number, level: string, block_id: string, prompt: string, } | { "outcome": "fallback", report_format_version: number, reason: string, block_id: string, block_available: boolean, };

export type RestoreFallback = { report_format_version: number, reason: string, required_level: string | null, allowed_level: string | null, reason_landmark: Landmark | null, block_id: string, block_available: boolean, landmark: Landmark | null, deferred_effects: Array<Effect>, pending_effect: Effect | null, selected_choice_history: Array<string>, locale: string | null, };

export type RestoreReport = { "outcome": "resumed", report_format_version: number, level: string, block_id: string, prompt: string, schema_changed: boolean, compiler_changed: boolean, } | { "outcome": "fallback" } & RestoreFallback;

export type Scalar = { "kind": "string", value: string, } | { "kind": "integer", value: number, } | { "kind": "float", value: number, } | { "kind": "boolean", value: boolean, };

export type TaggedValue = { "kind": "identifier", value: string, } | { "kind": "string", value: string, } | { "kind": "integer", value: number, } | { "kind": "float", value: number, } | { "kind": "boolean", value: boolean, };
