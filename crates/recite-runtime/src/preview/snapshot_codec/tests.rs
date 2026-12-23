use super::span::SpanWire;
use super::wire::{
    EffectWire, PluralOutcomeWire, PluralResolutionWire, PromptWire, StatusWire,
    WaitingForChoiceWire, WaitingForEffectWire,
};
use crate::{DialogueArgument, DialogueEffectRequest};
use recite_core::{EffectId, SourcePosition, SourceSpan, ast::EffectMode, po::PluralArm};
use serde::Serialize;

#[test]
fn nested_source_span_unknown_field_is_rejected() {
    let bytes = [
        0x84, 0xa4, b'f', b'i', b'l', b'e', 0xa1, b'f', 0xa5, b's', b't', b'a', b'r', b't', 0x82,
        0xa4, b'l', b'i', b'n', b'e', 1, 0xa6, b'c', b'o', b'l', b'u', b'm', b'n', 1, 0xa3, b'e',
        b'n', b'd', 0xc0, 0xa7, b'u', b'n', b'k', b'n', b'o', b'w', b'n', 0xc0,
    ];
    assert!(rmp_serde::from_slice::<SpanWire>(&bytes).is_err());
}

fn plural_resolution_wire(outcome: PluralOutcomeWire) -> PluralResolutionWire {
    PluralResolutionWire {
        attempts: Vec::new(),
        matched_locale: None,
        matched_context: None,
        matched_key: None,
        matched_arm: None,
        source_fallback_arm: None,
        outcome,
    }
}

fn with_match(mut wire: PluralResolutionWire) -> PluralResolutionWire {
    wire.matched_locale = Some("fr".to_owned());
    wire.matched_context = Some("line".to_owned());
    wire.matched_key = Some("@key".to_owned());
    wire
}

#[test]
fn plural_resolution_rejects_attempt_only_outcome() {
    let wire = plural_resolution_wire(PluralOutcomeWire::Matched);
    assert!(wire.into_resolution(PluralArm::new(0)).is_err());
}

#[test]
fn plural_resolution_decodes_consistent_outcomes() {
    let mut translated = with_match(plural_resolution_wire(PluralOutcomeWire::Translated));
    translated.matched_arm = Some(PluralArm::new(2));
    assert_eq!(
        translated
            .into_resolution(PluralArm::new(2))
            .expect("translated")
            .outcome,
        crate::DialoguePluralResolutionOutcome::Translated {
            matched: Some(crate::localisation::LocaleMatch::new(
                recite_core::LocaleId::new("fr").expect("locale"),
                "line",
                "@key"
            )),
        }
    );
    let mut fallback = plural_resolution_wire(PluralOutcomeWire::EnglishSourceFallback);
    fallback.source_fallback_arm = Some(PluralArm::new(1));
    assert_eq!(
        fallback
            .into_resolution(PluralArm::new(1))
            .expect("fallback")
            .outcome,
        crate::DialoguePluralResolutionOutcome::EnglishSourceFallback
    );
}

#[test]
fn plural_resolution_rejects_contradictory_saved_fields() {
    let translated = |matched_arm: Option<usize>, source_fallback_arm: Option<usize>| {
        let mut wire = plural_resolution_wire(PluralOutcomeWire::Translated);
        wire.matched_arm = matched_arm.map(PluralArm::new);
        wire.source_fallback_arm = source_fallback_arm.map(PluralArm::new);
        wire
    };
    let fallback = |source_fallback_arm: Option<usize>| {
        let mut wire = plural_resolution_wire(PluralOutcomeWire::EnglishSourceFallback);
        wire.source_fallback_arm = source_fallback_arm.map(PluralArm::new);
        wire
    };
    let mut partial_match = translated(Some(1), None);
    partial_match.matched_locale = Some("fr".to_owned());
    for (case, wire) in [
        ("translated without arm", translated(None, None)),
        ("translated arm differs", translated(Some(0), None)),
        ("translated with fallback arm", translated(Some(1), Some(1))),
        ("fallback without arm", fallback(None)),
        ("fallback arm differs", fallback(Some(0))),
        ("fallback with match", with_match(fallback(Some(1)))),
        ("partial match", partial_match),
    ] {
        assert!(wire.into_resolution(PluralArm::new(1)).is_err(), "{case}");
    }
}

#[test]
fn waiting_for_choice_rejects_unknown_variant_payload_fields() {
    let payload = WaitingForChoiceWire {
        prompt: Box::new(PromptWire {
            block: "start".to_owned(),
            line: None,
            choices: Vec::new(),
            plural_arm_count: None,
            line_projection: None,
            choice_projection: Vec::new(),
        }),
    };
    let valid_payload = rmp_serde::to_vec_named(&payload).expect("choice payload");
    assert_eq!(
        rmp_serde::to_vec_named(&LegacyStatusWire::WaitingForChoice {
            prompt: payload.prompt.clone(),
        })
        .expect("legacy choice payload"),
        rmp_serde::to_vec_named(&StatusWire::WaitingForChoice(payload))
            .expect("new choice payload")
    );
    assert!(
        rmp_serde::from_slice::<StatusWire>(&tagged_status(
            "WaitingForChoice",
            valid_payload.clone(),
        ))
        .is_ok()
    );
    let mut invalid_payload = valid_payload;
    assert_eq!(invalid_payload.first(), Some(&0x81));
    invalid_payload[0] = 0x82;
    invalid_payload.extend_from_slice(&[
        0xa8, b'u', b'n', b'e', b'x', b'p', b'e', b'c', b't', b'e', b'd', 0xc0,
    ]);
    let bytes = tagged_status("WaitingForChoice", invalid_payload);

    assert!(rmp_serde::from_slice::<StatusWire>(&bytes).is_err());
}

#[test]
fn status_rejects_multiple_outer_variant_entries() {
    let payload = WaitingForChoiceWire {
        prompt: Box::new(PromptWire {
            block: "start".to_owned(),
            line: None,
            choices: Vec::new(),
            plural_arm_count: None,
            line_projection: None,
            choice_projection: Vec::new(),
        }),
    };
    let mut bytes = tagged_status(
        "WaitingForChoice",
        rmp_serde::to_vec_named(&payload).expect("choice payload"),
    );
    assert!(rmp_serde::from_slice::<StatusWire>(&bytes).is_ok());

    bytes[0] = 0x82;
    bytes.extend_from_slice(&[
        0xa5, b'E', b'n', b'd', b'e', b'd', 0xa5, b'E', b'n', b'd', b'e', b'd',
    ]);
    assert!(rmp_serde::from_slice::<StatusWire>(&bytes).is_err());
}

#[test]
fn waiting_for_effect_rejects_unknown_variant_payload_fields() {
    let effect = DialogueEffectRequest {
        id: EffectId::new("effect").expect("effect id"),
        mode: EffectMode::Blocking,
        function: "f".to_owned(),
        args: vec![DialogueArgument::Identifier("start".to_owned())],
        source_span: SourceSpan::point(
            "dialogue.recite",
            SourcePosition::new(1, 1).expect("source position"),
        ),
    };
    let payload = WaitingForEffectWire {
        effect: EffectWire::from_effect(&effect),
    };
    let valid_payload = rmp_serde::to_vec_named(&payload).expect("effect payload");
    assert_eq!(
        rmp_serde::to_vec_named(&LegacyStatusWire::WaitingForEffect {
            effect: payload.effect.clone(),
        })
        .expect("legacy effect payload"),
        rmp_serde::to_vec_named(&StatusWire::WaitingForEffect(payload))
            .expect("new effect payload")
    );
    assert!(
        rmp_serde::from_slice::<StatusWire>(&tagged_status(
            "WaitingForEffect",
            valid_payload.clone(),
        ))
        .is_ok()
    );
    let mut invalid_payload = valid_payload;
    assert_eq!(invalid_payload.first(), Some(&0x81));
    invalid_payload[0] = 0x82;
    invalid_payload.extend_from_slice(&[
        0xa8, b'u', b'n', b'e', b'x', b'p', b'e', b'c', b't', b'e', b'd', 0xc0,
    ]);
    let status = tagged_status("WaitingForEffect", invalid_payload);

    assert!(rmp_serde::from_slice::<StatusWire>(&status).is_err());
}

#[derive(Serialize)]
enum LegacyStatusWire {
    WaitingForChoice { prompt: Box<PromptWire> },
    WaitingForEffect { effect: EffectWire },
}

fn tagged_status(variant: &str, payload: Vec<u8>) -> Vec<u8> {
    let mut bytes = vec![0x81, 0xa0 + u8::try_from(variant.len()).expect("in range")];
    bytes.extend_from_slice(variant.as_bytes());
    bytes.extend(payload);
    bytes
}
