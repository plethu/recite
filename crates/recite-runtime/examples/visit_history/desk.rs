use std::{collections::BTreeSet, error::Error, io};

use recite_core::{ChoiceId, EffectId, compiled::DialogueRef};
use recite_runtime::{
    ConditionArgument, ConditionEvaluationError, ConditionQuery, ConditionValue, DialogueArgument,
    DialogueContext, DialogueEvent, DialogueSession, EffectAck, EffectMode, acknowledge_effect,
    choose, next,
    snapshot::{DialogueSessionSnapshot, restore_session, snapshot_session},
    start_scene,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Deserialize, Serialize)]
pub(super) struct DeskHistory {
    pub(super) visits: u32,
    pub(super) topics: BTreeSet<String>,
}

impl DialogueContext for DeskHistory {
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<ConditionValue, ConditionEvaluationError> {
        let mut args = query.arguments().into_iter();
        let result = match (query.function(), args.next(), args.next()) {
            ("returning_to_desk", None, None) => self.visits > 1,
            ("asked", Some(ConditionArgument::Identifier(topic)), None) => {
                self.topics.contains(topic)
            }
            _ => {
                return Err(ConditionEvaluationError::new(format!(
                    "unsupported harbour query {query:?}"
                )));
            }
        };
        Ok(ConditionValue::Bool(result))
    }
}

#[derive(Deserialize, Serialize)]
struct Save {
    history: DeskHistory,
    applied_pending: Option<String>,
    session: DialogueSessionSnapshot,
}

pub(super) struct Desk<'a> {
    asset: DialogueRef<'a>,
    session: DialogueSession,
    pub(super) history: DeskHistory,
    // The session can have only one unacknowledged blocking request.
    applied_pending: Option<String>,
}

impl<'a> Desk<'a> {
    pub(super) fn start(
        asset: impl Into<DialogueRef<'a>>,
        history: DeskHistory,
    ) -> Result<Self, Box<dyn Error>> {
        let asset = asset.into();
        Ok(Self {
            asset,
            session: start_scene(asset, None)?,
            history,
            applied_pending: None,
        })
    }

    pub(super) fn next(&mut self) -> Result<DialogueEvent, Box<dyn Error>> {
        Ok(next(self.asset, &mut self.session, &self.history)?)
    }

    pub(super) fn choose(&mut self, id: &str) -> Result<DialogueEvent, Box<dyn Error>> {
        Ok(choose(
            self.asset,
            &mut self.session,
            ChoiceId::new(id)?,
            &self.history,
        )?)
    }

    pub(super) fn apply_pending(&mut self) -> Result<EffectId, Box<dyn Error>> {
        let effect = self
            .session
            .pending_effect()
            .ok_or_else(|| io::Error::other("expected a pending harbour effect"))?;
        if self.applied_pending.as_deref() == Some(effect.id.as_str()) {
            return Ok(effect.id.clone());
        }

        match (
            effect.mode,
            effect.function.as_str(),
            effect.args.as_slice(),
        ) {
            (EffectMode::Blocking, "record_desk_visit", []) => {
                self.history.visits = self
                    .history
                    .visits
                    .checked_add(1)
                    .ok_or_else(|| io::Error::other("harbour visit count overflow"))?;
            }
            (EffectMode::Blocking, "remember_topic", [DialogueArgument::Identifier(topic)]) => {
                self.history.topics.insert(topic.clone());
            }
            _ => {
                return Err(
                    io::Error::other(format!("unsupported harbour effect {effect:?}")).into(),
                );
            }
        }
        self.applied_pending = Some(effect.id.as_str().to_owned());
        Ok(effect.id.clone())
    }

    pub(super) fn complete_pending(&mut self) -> Result<(), Box<dyn Error>> {
        let effect_id = self.apply_pending()?;
        acknowledge_effect(&mut self.session, effect_id, EffectAck::Completed)?;
        self.applied_pending = None;
        Ok(())
    }

    pub(super) fn save(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        Ok(serde_json::to_vec_pretty(&Save {
            history: self.history.clone(),
            applied_pending: self.applied_pending.clone(),
            session: snapshot_session(self.asset, &self.session)?,
        })?)
    }

    pub(super) fn restore(
        asset: impl Into<DialogueRef<'a>>,
        bytes: &[u8],
    ) -> Result<Self, Box<dyn Error>> {
        let asset = asset.into();
        let saved: Save = serde_json::from_slice(bytes)?;
        let session = restore_session(asset, &saved.session)?;
        if let Some(applied) = &saved.applied_pending
            && session.pending_effect().map(|effect| effect.id.as_str()) != Some(applied.as_str())
        {
            return Err(
                io::Error::other("saved harbour effect receipt does not match session").into(),
            );
        }

        Ok(Self {
            asset,
            session,
            history: saved.history,
            applied_pending: saved.applied_pending,
        })
    }
}
