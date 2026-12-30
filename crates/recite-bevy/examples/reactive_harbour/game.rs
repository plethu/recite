use std::{
    collections::BTreeSet,
    sync::atomic::{AtomicUsize, Ordering},
};

use bevy_app::App;
use bevy_ecs::{
    resource::Resource,
    system::{In, ResMut},
    world::World,
};
use recite_bevy::{
    DialogueArgument, ReciteAck, ReciteAppExt, ReciteArgument, ReciteCondition,
    ReciteConditionCall, ReciteEffect, ReciteEffectCall, ReciteId, ReciteSymbols, ReciteType,
    SchemaTypeRef,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Serialize, Deserialize, ReciteSymbols)]
enum LanternQuest {
    Unassigned,
    #[default]
    Searching,
    Returned,
}

#[derive(Clone, Copy, Serialize, Deserialize, ReciteSymbols)]
enum KnotResult {
    Passed,
    Failed,
}

#[derive(ReciteCondition)]
#[recite(returns = LanternQuest)]
struct LanternStage;

#[derive(ReciteCondition)]
struct SeamanshipAtLeast {
    minimum: i64,
}

#[derive(ReciteCondition)]
struct CompanionPresent {
    companion: Speaker,
}

struct Speaker(String);

impl ReciteType for Speaker {
    fn schema_type() -> SchemaTypeRef {
        SchemaTypeRef::Speaker
    }
}

impl ReciteArgument for Speaker {
    fn from_argument(argument: &DialogueArgument) -> Option<Self> {
        String::from_argument(argument).map(Self)
    }
}

#[derive(ReciteId)]
#[recite(name = "harbour_topic")]
struct Topic(String);

#[derive(ReciteCondition)]
struct Asked {
    topic: Topic,
}

#[derive(ReciteCondition)]
#[recite(returns = KnotResult, name = "knot_result")]
struct KnotResultQuery;

#[derive(ReciteEffect)]
#[recite(blocking)]
struct TryHarbourKnot {
    difficulty: i64,
}

#[derive(ReciteEffect)]
#[recite(blocking)]
struct RememberTopic {
    topic: Topic,
}

// The scene has one outstanding blocking effect. Its receipt and result live in the game save.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum Receipt {
    Knot(i64),
    Topic(String),
}

#[derive(Resource, Serialize, Deserialize)]
pub(super) struct Game {
    quest: LanternQuest,
    seamanship: i64,
    ives_present: bool,
    topics: BTreeSet<String>,
    knot: Option<KnotResult>,
    receipt: Option<Receipt>,
    pub(super) knot_attempts: usize,
    pub(super) topic_writes: usize,
    pub(super) keeper_name: String,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            quest: LanternQuest::Searching,
            seamanship: 3,
            ives_present: true,
            topics: BTreeSet::new(),
            knot: None,
            receipt: None,
            knot_attempts: 0,
            topic_writes: 0,
            keeper_name: "Gatekeeper".to_owned(),
        }
    }
}

impl Game {
    pub(super) fn improve_seamanship(&mut self) {
        self.seamanship = 5;
    }

    pub(super) fn return_to_gate(&mut self) {
        self.quest = LanternQuest::Returned;
        self.seamanship = 2;
        self.ives_present = false;
        "Gardienne".clone_into(&mut self.keeper_name);
    }

    pub(super) fn seal_remembered(&self) -> bool {
        self.topics.contains("seal")
    }

    pub(super) fn clear_receipt(&mut self) {
        self.receipt = None;
    }
}

#[derive(Resource, Default)]
pub(super) struct PendingAck(pub(super) Option<ReciteAck>);

#[derive(Resource, Default)]
pub(super) struct Queries(AtomicUsize);

impl Queries {
    pub(super) fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

fn query(world: &World) -> &Game {
    world
        .resource::<Queries>()
        .0
        .fetch_add(1, Ordering::Relaxed);
    world.resource::<Game>()
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Game>()
        .init_resource::<Queries>()
        .init_resource::<PendingAck>()
        .add_recite_condition(|call: &ReciteConditionCall<LanternStage>| query(call.world).quest)
        .add_recite_condition(|call: &ReciteConditionCall<SeamanshipAtLeast>| {
            query(call.world).seamanship >= call.condition.minimum
        })
        .add_recite_condition(|call: &ReciteConditionCall<CompanionPresent>| {
            query(call.world).ives_present && call.condition.companion.0 == "ives"
        })
        .add_recite_condition(|call: &ReciteConditionCall<Asked>| {
            query(call.world).topics.contains(&call.condition.topic.0)
        })
        .add_recite_condition(|call: &ReciteConditionCall<KnotResultQuery>| {
            let Some(result) = query(call.world).knot else {
                unreachable!("the game resolves the knot before ack");
            };
            result
        })
        .add_recite_effect(try_harbour_knot)
        .add_recite_effect(remember_topic);
}

fn try_harbour_knot(
    In(call): In<ReciteEffectCall<TryHarbourKnot>>,
    mut game: ResMut<Game>,
    mut pending: ResMut<PendingAck>,
) {
    let difficulty = call.effect.difficulty;
    let receipt = Receipt::Knot(difficulty);
    if let Some(saved) = &game.receipt {
        assert_eq!(*saved, receipt);
    } else {
        game.knot_attempts += 1;
        game.knot = Some(if game.seamanship >= difficulty {
            KnotResult::Passed
        } else {
            KnotResult::Failed
        });
        game.receipt = Some(receipt);
    }
    pending.0 = Some(call.ack);
}

fn remember_topic(
    In(call): In<ReciteEffectCall<RememberTopic>>,
    mut game: ResMut<Game>,
    mut pending: ResMut<PendingAck>,
) {
    let topic = call.effect.topic.0;
    let receipt = Receipt::Topic(topic.clone());
    if let Some(saved) = &game.receipt {
        assert_eq!(*saved, receipt);
    } else {
        if game.topics.insert(topic) {
            game.topic_writes += 1;
        }
        game.receipt = Some(receipt);
    }
    pending.0 = Some(call.ack);
}
