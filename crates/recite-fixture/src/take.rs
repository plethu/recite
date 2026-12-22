//! What one play answered, to be written down as a fixture.

use std::collections::BTreeMap;

use recite_core::ChoiceId;
use recite_runtime::ConditionValue;
use recite_runtime::preview::{PreviewConditionResult, PreviewEvent};

use crate::query::condition_query;

#[derive(Debug, Default, PartialEq)]
pub struct Take {
    pub(crate) conditions: Vec<(String, Vec<ConditionValue>)>,
    positions: BTreeMap<String, usize>,
    pub(crate) replies: Vec<ChoiceId>,
    pub(crate) acknowledged: bool,
}

impl Take {
    /// The answers behind a preview's `events`, since its last restart.
    #[must_use]
    pub fn of_run(events: &[PreviewEvent]) -> Self {
        let mut take = Self::default();
        let mut unsettled = Vec::new();
        let mut just_answered = false;
        for event in events {
            match event {
                PreviewEvent::ConditionResult {
                    request,
                    result: PreviewConditionResult::Value(value),
                } => unsettled.push((condition_query(request), value.clone())),
                // An error straight after an answer abandons the step, which then asks for every
                // answer again. After a request, only the refused answer is asked for again.
                PreviewEvent::Error(_) if just_answered => unsettled.clear(),
                PreviewEvent::Restarted { .. } => {
                    take = Self::default();
                    unsettled.clear();
                }
                PreviewEvent::ChoiceSelected { choice_id, .. } => take.reply(choice_id.clone()),
                PreviewEvent::EffectAcknowledged { .. } => take.acknowledge(),
                PreviewEvent::Line(_)
                | PreviewEvent::Prompt(_)
                | PreviewEvent::EffectRequested(_)
                | PreviewEvent::End { .. } => {
                    for (query, value) in unsettled.drain(..) {
                        take.answer(query, value);
                    }
                }
                _ => {}
            }
            just_answered = matches!(event, PreviewEvent::ConditionResult { .. });
        }
        take
    }

    /// Keeps one value for each condition that was always answered the same.
    #[must_use]
    pub(crate) fn settled(mut self) -> Self {
        for (_, answers) in &mut self.conditions {
            if answers.iter().all(|answer| Some(answer) == answers.first()) {
                answers.truncate(1);
            }
        }
        self
    }

    pub fn reply(&mut self, choice: ChoiceId) {
        self.replies.push(choice);
    }

    pub fn answer(&mut self, query: String, value: ConditionValue) {
        if let Some(position) = self.positions.get(&query) {
            self.conditions[*position].1.push(value);
        } else {
            self.positions.insert(query.clone(), self.conditions.len());
            self.conditions.push((query, vec![value]));
        }
    }

    pub fn retract(&mut self, query: &str) {
        if let Some(position) = self.positions.get(query) {
            self.conditions[*position].1.pop();
        }
    }

    pub fn acknowledge(&mut self) {
        self.acknowledged = true;
    }
}
