//! Highlights and editor hints for a long document, as an editor asks for them after an edit.
use std::collections::BTreeSet;
use std::fmt::Write as _;

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, CancellationToken, EditorHint, Highlight, SavedDocument,
    SnapshotGeneration,
};
use recite_core::{
    DocumentKey, StableIdGenerator,
    ast::EffectMode,
    schema::{EffectDefinition, ProjectSchema, SpeakerDefinition},
};

pub(super) struct Input {
    kernel: AuthoringKernel,
    key: DocumentKey,
    beats: usize,
}

pub(super) struct Presented {
    input: Input,
    highlights: Vec<Highlight>,
    hints: Vec<EditorHint>,
}

/// `beats` blocks with a default speaker, each holding a line that inherits it, a line that names
/// another, an effect and a divert to the next block.
pub(super) fn prepare(beats: usize) -> Input {
    let mut schema = ProjectSchema::empty_v1();
    for speaker in ["mara", "courier"] {
        schema
            .speakers
            .insert(speaker.to_owned(), SpeakerDefinition::named(speaker));
    }
    schema.effects.insert(
        "ring_bell".to_owned(),
        EffectDefinition::new(BTreeSet::from([EffectMode::Immediate])),
    );
    let mut ids = StableIdGenerator::seeded(1);
    let mut source = String::new();
    for beat in 0..beats {
        let (first, second) = (ids.next_id(), ids.next_id());
        let next = (beat + 1) % beats;
        let _ = write!(
            source,
            ":: beat{beat} speaker=mara\n> @{first}\n  The courier waits by gate {beat}.\n> speaker=courier @{second}\n  Not for long.\n! immediate ring_bell()\n-> beat{next}\n\n"
        );
    }
    let key = DocumentKey::new("long.recite").unwrap_or_else(|error| panic!("key: {error}"));
    let mut kernel =
        AuthoringKernel::with_schema(schema).unwrap_or_else(|error| panic!("schema: {error}"));
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key.clone(), source)],
            [],
        ))
        .unwrap_or_else(|error| panic!("document: {error}"));
    Input { kernel, key, beats }
}

pub(super) fn present(input: Input) -> Presented {
    let control = CancellationToken::new();
    let snapshot = input.kernel.snapshot();
    let query = snapshot.query(&control);
    let highlights = query.highlights(&input.key);
    let hints = query.editor_hints(&input.key, 1..=u32::MAX);
    Presented {
        input,
        highlights,
        hints,
    }
}

pub(super) fn validate(presented: Presented) {
    let Presented {
        input,
        highlights,
        hints,
    } = presented;
    // Per beat: the block's speaker, two stable IDs, the named speaker and the effect.
    assert_eq!(highlights.len(), input.beats * 5);
    // Per beat: the block's incoming link and the inherited speaker.
    assert_eq!(hints.len(), input.beats * 2);
    assert!(hints.iter().all(|hint| match hint {
        EditorHint::IncomingLinks { count, .. } => *count == 1,
        _ => true,
    }));
}
