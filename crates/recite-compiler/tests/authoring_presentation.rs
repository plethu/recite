//! Highlights and editor hints: what the schema names, and facts the text leaves implicit.

use std::collections::BTreeSet;

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, CancellationToken, EditorHint, Highlight, HighlightKind,
    SavedDocument, SnapshotGeneration,
};
use recite_core::{
    DocumentKey, SourcePosition,
    ast::EffectMode,
    schema::{
        ConditionDefinition, ConditionReturnType, EffectDefinition, EnumTypeDefinition,
        MetadataDefinition, MetadataTarget, ParameterDefinition, ProjectSchema,
        SchemaTypeDefinition, SchemaTypeRef, SpeakerDefinition,
    },
};

const MAIN: &str = concat!(
    ":: comms default speaker=handler\n",
    "> @plan\n",
    "  Guard changes at midnight.\n",
    "> speaker=maya addressee=handler states=[ready,jammed] mood=ready @note\n",
    "  Three minutes.\n",
    "> speaker=ghost @odd\n",
    "  Who said that?\n",
    ":match lift_status()\n",
    "  :case ready\n",
    "    -> comms\n",
    "  :case jammed\n",
    "    -> END\n",
    "  :case _\n",
    "    -> other.recite::finish\n",
    "! immediate open(locked)\n",
    "! immediate shake(locked)\n",
    ":if can_speak(maya)\n",
    "  > @inside\n",
    "    Still here.\n",
    "-> END\n",
);

const OTHER: &str = ":: finish\n-> main.recite::comms\n:: aside\n-> END\n";
const ENTRY: &str = ":: opening default\n-> END\n";

fn key(value: &str) -> DocumentKey {
    DocumentKey::new(value).expect("valid document key")
}

fn position(line: u32, column: u32) -> SourcePosition {
    SourcePosition::new(line, column).expect("valid source position")
}

fn schema() -> ProjectSchema {
    let mut schema = ProjectSchema::empty_v1();
    for speaker in ["handler", "maya"] {
        schema
            .speakers
            .insert(speaker.to_owned(), SpeakerDefinition::named(speaker));
    }
    let lift = BTreeSet::from(["ready".to_owned(), "locked".to_owned()]);
    schema.types.insert(
        "lift".to_owned(),
        SchemaTypeDefinition::Enum(EnumTypeDefinition::new(lift)),
    );
    let line = BTreeSet::from([MetadataTarget::Line]);
    schema.metadata.insert(
        "addressee".to_owned(),
        MetadataDefinition::new(line.clone(), SchemaTypeRef::Speaker),
    );
    schema.metadata.insert(
        "states".to_owned(),
        MetadataDefinition::new(line, SchemaTypeRef::Enum("lift".to_owned())),
    );
    schema.conditions.insert("lift_status".to_owned(), {
        let mut condition = ConditionDefinition::default();
        condition.returns = ConditionReturnType::Enum("lift".to_owned());
        condition
    });
    schema.conditions.insert("can_speak".to_owned(), {
        let mut condition = ConditionDefinition::default();
        condition.params = vec![ParameterDefinition::new("actor", SchemaTypeRef::Speaker)];
        condition
    });
    schema.effects.insert("open".to_owned(), {
        let mut effect = EffectDefinition::new(BTreeSet::from([EffectMode::Immediate]));
        effect.params = vec![ParameterDefinition::new(
            "state",
            SchemaTypeRef::Enum("lift".to_owned()),
        )];
        effect
    });
    schema
}

fn kernel(schema: Option<ProjectSchema>) -> AuthoringKernel {
    kernel_of(
        schema,
        [
            SavedDocument::new(key("main.recite"), MAIN),
            SavedDocument::new(key("other.recite"), OTHER),
            SavedDocument::new(key("entry.recite"), ENTRY),
        ],
    )
}

fn kernel_of(
    schema: Option<ProjectSchema>,
    documents: impl IntoIterator<Item = SavedDocument>,
) -> AuthoringKernel {
    let mut kernel = match schema {
        Some(schema) => AuthoringKernel::with_schema(schema).expect("valid schema"),
        None => AuthoringKernel::new(),
    };
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            documents,
            [],
        ))
        .expect("documents accepted");
    kernel
}

/// Each highlight as its kind and the text it covers.
fn highlighted(kernel: &AuthoringKernel) -> Vec<(HighlightKind, String)> {
    let control = CancellationToken::new();
    let snapshot = kernel.snapshot();
    let lines: Vec<&str> = MAIN.lines().collect();
    snapshot
        .query(&control)
        .highlights(&key("main.recite"))
        .into_iter()
        .map(
            |Highlight {
                 kind, start, end, ..
             }| {
                assert_eq!(start.line(), end.line(), "a highlight stays on one line");
                let line = lines[start.line() as usize - 1];
                let text: String = line
                    .chars()
                    .skip(start.column() as usize - 1)
                    .take((end.column() - start.column() + 1) as usize)
                    .collect();
                (kind, text)
            },
        )
        .collect()
}

#[test]
fn highlights_name_what_the_schema_declares_in_source_order() {
    use HighlightKind::{Condition, Effect, EnumVariant, Speaker, StableId};
    let expected = [
        (Speaker, "handler"),
        (StableId, "@plan"),
        (Speaker, "maya"),
        (Speaker, "handler"),
        (EnumVariant, "ready"),
        (StableId, "@note"),
        (StableId, "@odd"),
        (Condition, "lift_status"),
        (EnumVariant, "ready"),
        (Effect, "open"),
        (EnumVariant, "locked"),
        (Condition, "can_speak"),
        (Speaker, "maya"),
        (StableId, "@inside"),
    ];
    let expected: Vec<_> = expected
        .into_iter()
        .map(|(kind, text)| (kind, text.to_owned()))
        .collect();
    assert_eq!(highlighted(&kernel(Some(schema()))), expected);
}

#[test]
fn without_a_schema_only_stable_ids_are_highlighted() {
    let found = highlighted(&kernel(None));
    assert_eq!(
        found,
        ["@plan", "@note", "@odd", "@inside"].map(|id| (HighlightKind::StableId, id.to_owned()))
    );
}

#[test]
fn hints_show_inherited_speakers_and_incoming_links_within_the_lines_asked_for() {
    let kernel = kernel(Some(schema()));
    let control = CancellationToken::new();
    let snapshot = kernel.snapshot();
    let query = snapshot.query(&control);
    let inherited = |line, column| EditorHint::InheritedSpeaker {
        at: position(line, column),
        speaker: "handler".to_owned(),
    };
    assert_eq!(
        query.editor_hints(&key("main.recite"), 1..=40),
        [
            EditorHint::IncomingLinks {
                at: position(1, 33),
                count: 2,
            },
            inherited(2, 2),
            inherited(18, 4),
        ]
    );
    assert_eq!(
        query.editor_hints(&key("main.recite"), 3..=17),
        [],
        "hints outside the lines asked for are left out"
    );
    assert_eq!(
        query.editor_hints(&key("other.recite"), 1..=4),
        [
            EditorHint::IncomingLinks {
                at: position(1, 10),
                count: 1,
            },
            EditorHint::IncomingLinks {
                at: position(3, 9),
                count: 0,
            },
        ]
    );
    assert_eq!(
        query.editor_hints(&key("entry.recite"), 1..=2),
        [],
        "the default block is entered without a link"
    );
}

#[test]
fn incoming_links_are_left_out_while_a_linking_document_is_not_fully_read() {
    let kernel = kernel_of(
        None,
        [
            SavedDocument::new(key("main.recite"), ":: comms\n-> END\n"),
            SavedDocument::new(
                key("other.recite"),
                ":: finish\n-> main.recite::comms\n  -> stray\n",
            ),
        ],
    );
    let control = CancellationToken::new();
    let snapshot = kernel.snapshot();
    assert_eq!(
        snapshot
            .query(&control)
            .editor_hints(&key("main.recite"), 1..=2),
        []
    );
}

#[test]
fn a_header_hint_ends_its_own_line_whatever_the_line_breaks() {
    let kernel = kernel_of(
        None,
        [SavedDocument::new(
            key("main.recite"),
            ":: comms  \r> @plan\r  Hello.\r-> comms\r",
        )],
    );
    let control = CancellationToken::new();
    let snapshot = kernel.snapshot();
    assert_eq!(
        snapshot
            .query(&control)
            .editor_hints(&key("main.recite"), 1..=4),
        [EditorHint::IncomingLinks {
            at: position(1, 9),
            count: 1,
        }]
    );
}
