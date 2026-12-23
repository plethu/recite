use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::schema::load_schema_manifest_str;
use recite_runtime::{
    ConditionValue,
    preview::{
        PreviewConditionResult, PreviewEvent, PreviewInputs, PreviewOptions, PreviewSession,
    },
};

#[test]
fn hidden_choice_and_reason_tree_survive_prompt_snapshot_restore() -> Result<(), String> {
    let asset = asset_with_reason()?;
    let mut source = PreviewSession::new(&asset, None, PreviewOptions::new())
        .map_err(|error| format!("source: {error:?}"))?;
    let first = source.step(PreviewInputs::new());
    let request = match first.events() {
        [PreviewEvent::ConditionRequested(request)] => request.clone(),
        events => return Err(format!("expected availability query, got {events:?}")),
    };
    let after_hidden = source.resolve(
        request.id(),
        PreviewConditionResult::Value(ConditionValue::Bool(false)),
        PreviewInputs::new(),
    );
    let request = match after_hidden.events() {
        [
            PreviewEvent::ConditionResult { .. },
            PreviewEvent::ConditionRequested(request),
        ] => request.clone(),
        events => return Err(format!("expected visible-choice query, got {events:?}")),
    };
    let output = source.resolve(
        request.id(),
        PreviewConditionResult::Value(ConditionValue::Bool(false)),
        PreviewInputs::new(),
    );
    if !matches!(
        output.events(),
        [
            PreviewEvent::ConditionResult { .. },
            PreviewEvent::Prompt(_)
        ]
    ) {
        return Err(format!(
            "expected condition result and prompt, got {:?}",
            output.events()
        ));
    }
    let Some(PreviewEvent::Prompt(prompt)) = output.events().last() else {
        return Err(format!("expected prompt event, got {:?}", output.events()));
    };
    assert_eq!(
        prompt
            .identity()
            .choices()
            .iter()
            .map(|choice| choice.as_str())
            .collect::<Vec<_>>(),
        ["rbgkhpf", "dzy442e"]
    );
    let locked = &prompt.choices()[0].availability;
    assert!(!locked.is_available());
    assert!(locked.primary_reason().is_some());
    assert!(locked.reason_tree().is_some());
    let snapshot = source
        .snapshot()
        .map_err(|error| format!("snapshot: {error:?}"))?;
    let mut restored = PreviewSession::new(&asset, None, PreviewOptions::new())
        .map_err(|error| format!("restored: {error:?}"))?;
    restored
        .restore(
            recite_runtime::preview::PreviewSnapshot::decode(
                &snapshot
                    .encode()
                    .map_err(|error| format!("encode: {error:?}"))?,
            )
            .map_err(|error| format!("decode: {error:?}"))?,
        )
        .map_err(|error| format!("restore: {error:?}"))?;
    assert_eq!(restored.state(), source.state());
    assert!(
        restored
            .trace()
            .events()
            .iter()
            .any(|event| matches!(event, PreviewEvent::Restored))
    );
    assert!(restored.transcript().events().iter().any(|event| matches!(
        event,
        recite_runtime::preview::PreviewTranscriptEvent::Restored
    )));
    Ok(())
}

fn asset_with_reason() -> Result<recite_core::compiled::CompiledDialogue, String> {
    let schema = load_schema_manifest_str(
        "fixtures/schema/valid/generated_manifest.json",
        include_str!("../../../fixtures/schema/valid/generated_manifest.json"),
    )
    .schema
    .ok_or_else(|| "generated schema is missing".to_owned())?;
    let report = CompileRequest::new(
        [CompileInput::new(
            "dialogue/preview.recite",
            concat!(
                ":: start default\n",
                ":if trust_gte(hazel, actor_b=rhea, threshold=3)\n",
                "  > @hidden_line\n    Hidden.\n",
                "    ? @hidden_choice\n      Hidden choice.\n      -> END\n",
                "> @w3xnt5r\n  Choose.\n",
                "  ? requires=(trust_gte(hazel, actor_b=rhea, threshold=3)) reason=innkeeper_trust_hint @rbgkhpf\n",
                "    Locked.\n    -> END\n",
                "  ? @dzy442e\n    Leave.\n    -> END\n",
            ),
        )],
        CompileOptions::new(
            recite_core::compiled::CompilerVersion::new("0.0.1")
                .map_err(|error| format!("version: {error:?}"))?,
            recite_core::compiled::CompiledAssetId::new("dialogue/preview.recitec")
                .map_err(|error| format!("asset id: {error:?}"))?,
            recite_core::compiled::SourceMapId::new("dialogue/preview.map")
                .map_err(|error| format!("map id: {error:?}"))?,
            schema.canonical_fingerprint(),
        ),
        Some(&schema),
    )
    .asset()
    .map_err(|error| format!("compile: {error:?}"))?;
    if !report.diagnostics.is_empty() {
        return Err(format!("diagnostics: {:?}", report.diagnostics));
    }
    report
        .asset
        .ok_or_else(|| "compiled asset is missing".to_owned())
        .map(|asset| asset.dialogue)
}
