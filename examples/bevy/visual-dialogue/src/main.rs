//! A dialogue box for a bundled scene: the speaker, the line and numbered choices, drawn with
//! `bevy_ui`. Space or Enter shows the next line, a number key picks a choice, and R starts again
//! at the end.
//!
//! The scene is compiled when the app starts, so the example needs no build step. A game loads the
//! `.recitec` files `recite compile` writes through the asset server instead, and keeps
//! `recite-compiler` out of its build.

use std::collections::{BTreeMap, VecDeque};

use bevy::prelude::*;
use recite_bevy::{
    ReciteAssetImport, ReciteAssetStatus, ReciteDialogueAsset, ReciteOutput, ReciteOutputValue,
    RecitePlugin, ReciteRequest, ReciteSchema, ReciteSet,
};
use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::compiled::{CompiledAssetId, CompilerVersion, SourceMapId};
use recite_core::schema::SpeakerDefinition;
use recite_runtime::{ChoiceAvailability, DialogueChoice, DialogueEvent, DialogueLine};

const SCENE: &str = include_str!("../assets/lighthouse.recite");
const SPEAKERS: [(&str, &str); 2] = [("keeper", "Wren, the keeper"), ("pilot", "Tomas")];

fn main() -> AppExit {
    let (asset, speakers) = match compile() {
        Ok(compiled) => compiled,
        Err(error) => {
            eprintln!("the bundled scene didn't compile: {error}");
            return AppExit::error();
        }
    };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Recite dialogue".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(RecitePlugin)
        .insert_resource(Bundled(Some(asset)))
        .insert_resource(Speakers(speakers))
        .init_resource::<Conversation>()
        .add_systems(Startup, (spawn_box, add_scene))
        .add_systems(
            Update,
            (
                start
                    .after(ReciteSet::PrepareContext)
                    .before(ReciteSet::ProcessRequests),
                receive.in_set(ReciteSet::Output),
                (respond, show).chain().after(receive),
            ),
        )
        .run()
}

/// The scene's speakers and their display names come from the schema the scene compiles against.
fn compile() -> Result<(ReciteDialogueAsset, BTreeMap<String, String>), Box<dyn std::error::Error>>
{
    let mut schema = ReciteSchema::new();
    for (id, name) in SPEAKERS {
        schema.speaker(
            id,
            SpeakerDefinition {
                display_name: Some(name.to_owned()),
            },
        )?;
    }
    let options = CompileOptions::new(
        CompilerVersion::new("0.1.0")?,
        CompiledAssetId::new("dialogue/lighthouse.recitec")?,
        SourceMapId::new("lighthouse-source-map")?,
        schema.schema().canonical_fingerprint(),
    );
    let report = CompileRequest::new(
        [CompileInput::new("dialogue/lighthouse.recite", SCENE)],
        options,
        Some(schema.schema()),
    )
    .asset()?;
    if !report.diagnostics.is_empty() {
        return Err(format!("{:?}", report.diagnostics).into());
    }
    let bytes = report.asset.ok_or("no compiled dialogue")?.messagepack;
    let speakers = schema
        .schema()
        .speakers
        .iter()
        .filter_map(|(id, speaker)| Some((id.clone(), speaker.display_name.clone()?)))
        .collect();
    Ok((ReciteDialogueAsset::from_bytes(&bytes)?, speakers))
}

/// The compiled scene, until `add_scene` moves it into Bevy's assets.
#[derive(Resource)]
struct Bundled(Option<ReciteDialogueAsset>);

#[derive(Resource)]
struct Speakers(BTreeMap<String, String>);

#[derive(Resource)]
struct Scene(Handle<ReciteDialogueAsset>);

/// What the box shows. Events arrive in batches up to the next choice or the end, so the lines
/// wait in `queue` and the box shows one at a time.
#[derive(Resource, Default)]
struct Conversation {
    queue: VecDeque<DialogueEvent>,
    showing: Showing,
}

#[derive(Default)]
enum Showing {
    /// Waiting for the session's next batch.
    #[default]
    Waiting,
    Line(DialogueLine),
    Choices {
        line: Option<DialogueLine>,
        choices: Vec<DialogueChoice>,
    },
    End,
    Failed(String),
}

/// Which part of the box a text node holds.
#[derive(Component, Clone, Copy)]
enum Part {
    Speaker,
    Line,
    Choices,
    Hint,
}

fn spawn_box(mut commands: Commands) {
    commands.spawn(Camera2d);
    let text = |size: f32, color: Color| (TextFont::from_font_size(size), TextColor(color));
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            padding: UiRect::all(px(32)),
            ..default()
        },
        children![(
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                padding: UiRect::all(px(24)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.11, 0.1, 0.14)),
            children![
                (
                    Part::Speaker,
                    Text::default(),
                    text(20., Color::srgb(0.95, 0.75, 0.45))
                ),
                (
                    Part::Line,
                    Text::default(),
                    text(26., Color::srgb(0.96, 0.95, 0.92))
                ),
                (
                    Part::Choices,
                    Text::default(),
                    text(22., Color::srgb(0.7, 0.85, 0.95))
                ),
                (
                    Part::Hint,
                    Text::default(),
                    text(16., Color::srgb(0.6, 0.6, 0.65))
                ),
            ],
        )],
    ));
}

fn add_scene(
    mut bundled: ResMut<Bundled>,
    mut assets: ResMut<Assets<ReciteDialogueAsset>>,
    mut commands: Commands,
) {
    if let Some(asset) = bundled.0.take() {
        commands.insert_resource(Scene(assets.add(asset)));
    }
}

/// Starts the conversation once the plugin has accepted the scene, which it reports a frame after
/// the asset arrives. Later acceptances are reloads, which apply to the next session.
fn start(
    mut statuses: MessageReader<ReciteAssetStatus>,
    scene: Option<Res<Scene>>,
    mut started: Local<bool>,
    mut conversation: ResMut<Conversation>,
    mut requests: MessageWriter<ReciteRequest>,
) {
    let Some(scene) = scene else {
        return;
    };
    for status in statuses
        .read()
        .filter(|status| status.handle_id == scene.0.id())
    {
        match &status.import {
            ReciteAssetImport::Accepted { .. } if !*started => {
                requests.write(ReciteRequest::start(scene.0.clone()));
                *started = true;
            }
            ReciteAssetImport::Rejected { error, .. } => {
                conversation.showing = Showing::Failed(error.to_string());
            }
            _ => {}
        }
    }
}

fn receive(mut outputs: MessageReader<ReciteOutput>, mut conversation: ResMut<Conversation>) {
    for output in outputs.read() {
        match &output.value {
            ReciteOutputValue::Dialogue(events) => {
                conversation.queue.extend(events.iter().cloned())
            }
            ReciteOutputValue::Error { error, .. } => {
                conversation.showing = Showing::Failed(error.to_string());
            }
            _ => {}
        }
    }
}

fn respond(
    keys: Res<ButtonInput<KeyCode>>,
    scene: Option<Res<Scene>>,
    mut conversation: ResMut<Conversation>,
    mut requests: MessageWriter<ReciteRequest>,
) {
    let next = keys.any_just_pressed([KeyCode::Space, KeyCode::Enter]);
    match &conversation.showing {
        Showing::Line(_) if next => conversation.showing = Showing::Waiting,
        Showing::Choices { choices, .. } => {
            let Some(choice) = DIGITS
                .iter()
                .position(|key| keys.just_pressed(*key))
                .and_then(|index| available(choices).nth(index))
            else {
                return;
            };
            requests.write(ReciteRequest::SelectChoice(choice.id.clone()));
            conversation.showing = Showing::Waiting;
        }
        Showing::End if keys.just_pressed(KeyCode::KeyR) => {
            if let Some(scene) = scene {
                // The session stays open after its end until the game ends it.
                requests.write(ReciteRequest::End);
                requests.write(ReciteRequest::start(scene.0.clone()));
                conversation.showing = Showing::Waiting;
            }
        }
        _ => {}
    }
    // Take the next event once the box has nothing to show.
    while matches!(conversation.showing, Showing::Waiting) {
        let Some(event) = conversation.queue.pop_front() else {
            break;
        };
        conversation.showing = match event {
            DialogueEvent::Line(line) => Showing::Line(line),
            DialogueEvent::Prompt { line, choices } => Showing::Choices { line, choices },
            DialogueEvent::End { .. } => Showing::End,
            // This scene requests no effects. A game runs them in its own systems and acknowledges
            // blocking ones with `ReciteRequest::AcknowledgeEffect`.
            _ => Showing::Waiting,
        };
    }
}

const DIGITS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

fn available(choices: &[DialogueChoice]) -> impl Iterator<Item = &DialogueChoice> {
    choices
        .iter()
        .filter(|choice| matches!(choice.availability, ChoiceAvailability::Available))
}

fn show(
    conversation: Res<Conversation>,
    speakers: Res<Speakers>,
    mut texts: Query<(&Part, &mut Text)>,
) {
    if !conversation.is_changed() {
        return;
    }
    // A speaker shows by its schema display name, falling back to its id.
    let name = |said: &DialogueLine| {
        said.speaker.as_ref().map_or_else(String::new, |id| {
            speakers
                .0
                .get(id.as_str())
                .cloned()
                .unwrap_or_else(|| id.to_string())
        })
    };
    let (who, said, options, help) = match &conversation.showing {
        Showing::Waiting => return,
        Showing::Line(said) => (
            name(said),
            said.text.clone(),
            String::new(),
            "Space to continue",
        ),
        Showing::Choices {
            line: said,
            choices,
        } => (
            said.as_ref().map(name).unwrap_or_default(),
            said.as_ref()
                .map(|said| said.text.clone())
                .unwrap_or_default(),
            available(choices)
                .enumerate()
                .map(|(index, choice)| format!("{}. {}", index + 1, choice.text))
                .collect::<Vec<_>>()
                .join("\n"),
            "Press a number to choose",
        ),
        Showing::End => (
            String::new(),
            "The end.".to_owned(),
            String::new(),
            "R to start again",
        ),
        Showing::Failed(error) => (String::new(), error.clone(), String::new(), ""),
    };
    for (part, mut text) in &mut texts {
        text.0 = match part {
            Part::Speaker => who.clone(),
            Part::Line => said.clone(),
            Part::Choices => options.clone(),
            Part::Hint => help.to_owned(),
        };
    }
}
