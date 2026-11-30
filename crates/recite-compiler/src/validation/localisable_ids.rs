//! Frozen identity shape is local; collisions belong to project validation.
use super::{incremental::ValidationPhase, state::Validator};
use crate::diagnostics;
use recite_core::{
    ChoiceId, LineId, SourceId, SourceSpan,
    ast::{Choice, Line},
};
use std::collections::btree_map::Entry;

impl<'a> Validator<'a> {
    pub(crate) fn validate_line_localisable_id(&mut self, line: &'a Line) {
        match &line.source_id {
            SourceId::Frozen(_) => {
                if self.phase != ValidationPhase::Local
                    && let Some(id) = line.id.as_ref()
                {
                    self.validate_project_line_id(id, &line.span);
                }
            }
            // Shape diagnostics are local; the project phase reports collisions only.
            _ if self.phase == ValidationPhase::Project => {}
            SourceId::Missing => self.diagnostics.push(diagnostics::missing_line_id(line)),
            SourceId::Malformed { .. } => self
                .diagnostics
                .push(diagnostics::malformed_line_id(line, &line.source_id)),
        }
    }

    pub(crate) fn validate_choice_localisable_id(&mut self, choice: &'a Choice) {
        match &choice.source_id {
            SourceId::Frozen(_) => {
                if self.phase != ValidationPhase::Local
                    && let Some(id) = choice.id.as_ref()
                {
                    self.validate_project_choice_id(id, &choice.span);
                }
            }
            // Shape diagnostics are local; the project phase reports collisions only.
            _ if self.phase == ValidationPhase::Project => {}
            SourceId::Missing => self
                .diagnostics
                .push(diagnostics::missing_choice_id(choice)),
            SourceId::Malformed { .. } => self
                .diagnostics
                .push(diagnostics::malformed_choice_id(choice, &choice.source_id)),
        }
    }

    pub(super) fn validate_project_line_id(&mut self, id: &'a LineId, span: &'a SourceSpan) {
        if let Some(first_span) = self.record_localisable_id(id.as_str(), span) {
            self.diagnostics.push(diagnostics::duplicate_line_id(
                span.clone(),
                id,
                first_span.clone(),
            ));
        }
    }

    pub(super) fn validate_project_choice_id(&mut self, id: &'a ChoiceId, span: &'a SourceSpan) {
        if let Some(first_span) = self.record_localisable_id(id.as_str(), span) {
            self.diagnostics.push(diagnostics::duplicate_choice_id(
                span.clone(),
                id,
                first_span.clone(),
            ));
        }
    }

    fn record_localisable_id(
        &mut self,
        id: &'a str,
        span: &'a SourceSpan,
    ) -> Option<&'a SourceSpan> {
        match self.localisable_ids.entry(id) {
            Entry::Occupied(mut entry) => {
                let first = *entry.get();
                if self.project_complete || first.file == span.file {
                    Some(first)
                } else {
                    entry.insert(span);
                    None
                }
            }
            Entry::Vacant(entry) => {
                entry.insert(span);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
