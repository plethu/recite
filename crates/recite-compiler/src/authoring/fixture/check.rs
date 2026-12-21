use std::collections::{BTreeMap, BTreeSet};

use recite_core::SourceRecoveryClass::{
    AstStructure, BlockDefinitions, BlockReferences, StableIds,
};
use recite_core::diagnostic_contracts::{arguments, project};
use recite_core::project::ProjectScene;
use recite_core::{BlockId, Diagnostic, SourcePosition, SourceSpan};

use super::super::{AuthoringQuery, SourceRange, StableIdKind, StableIdSummary};
use super::FixtureSource;
use crate::validation::Names;

impl AuthoringQuery<'_> {
    /// The choices listed in `fixture` that no run of `scene` could take. `file` is the name its
    /// diagnostics carry.
    ///
    /// Nothing is reported while any of the project's dialogue is missing or doesn't parse, since
    /// that could be where the choice is.
    #[must_use]
    pub fn fixture_diagnostics(
        &self,
        file: &str,
        fixture: &FixtureSource,
        scene: Option<&ProjectScene>,
    ) -> Vec<Diagnostic> {
        let read_whole = |class| {
            self.documents()
                .iter()
                .all(|document| document.participation().completeness(class).is_complete())
        };
        if !self.project_complete
            || ![AstStructure, StableIds, BlockDefinitions, BlockReferences]
                .into_iter()
                .all(read_whole)
            || fixture.choices().is_empty()
        {
            return Vec::new();
        }
        let listed = fixture
            .choices()
            .iter()
            .map(|choice| choice.id.as_str())
            .collect::<BTreeSet<_>>();
        let known = self.choice_headers(&listed);
        let reached = scene.and_then(|scene| Some((scene, reachable_blocks(self, &scene.block)?)));
        let mut names = None;
        let mut diagnostics = Vec::new();
        for choice in fixture
            .choices()
            .iter()
            .filter(|choice| !choice.id.is_empty())
        {
            let span = span(file, choice.range);
            let Some(header) = known.get(choice.id.as_str()) else {
                let names = names.get_or_insert_with(|| Names::new(self.choice_ids()));
                diagnostics.push(unknown_choice(&choice.id, span, names.closest(&choice.id)));
                continue;
            };
            if let Some((scene, reached)) = &reached
                && !reached.contains(header.enclosing_block())
            {
                diagnostics.push(outside_scene(&choice.id, scene, span, header));
            }
        }
        diagnostics
    }

    fn choice_headers(&self, ids: &BTreeSet<&str>) -> BTreeMap<&str, &StableIdSummary> {
        self.choice_summaries()
            .filter_map(|stable| {
                let id = stable.source_id().stable_id()?.as_str();
                ids.contains(id).then_some((id, stable))
            })
            .collect()
    }

    fn choice_ids(&self) -> impl Iterator<Item = &str> {
        self.choice_summaries()
            .filter_map(|stable| Some(stable.source_id().stable_id()?.as_str()))
    }

    fn choice_summaries(&self) -> impl Iterator<Item = &StableIdSummary> {
        self.documents()
            .iter()
            .flat_map(|document| document.summary().stable_ids())
            .filter(|stable| stable.kind() == StableIdKind::Choice)
    }
}

/// The blocks a run from `start` could enter, whichever way its conditions go. `None` when no
/// block has that name.
pub(super) fn reachable_blocks(
    query: &AuthoringQuery<'_>,
    start: &str,
) -> Option<BTreeSet<BlockId>> {
    let mut targets = BTreeMap::<&BlockId, Vec<&BlockId>>::new();
    for document in query.documents() {
        let summary = document.summary();
        let blocks = summary.blocks();
        for block in blocks {
            targets.entry(block.id()).or_default();
        }
        for reference in summary.block_references() {
            let after =
                blocks.partition_point(|block| block.span().start <= reference.span().start);
            if let Some(block) = after.checked_sub(1).and_then(|index| blocks.get(index)) {
                targets
                    .entry(block.id())
                    .or_default()
                    .push(reference.block_id());
            }
        }
    }
    let (start, _) = targets.iter().find(|(id, _)| id.as_str() == start)?;
    let mut reached = BTreeSet::new();
    let mut pending = vec![*start];
    while let Some(block) = pending.pop() {
        if reached.insert(block.clone()) {
            pending.extend(targets.get(block).into_iter().flatten().copied());
        }
    }
    Some(reached)
}

/// A diagnostic's span ends on its last character rather than after it.
fn span(file: &str, range: SourceRange) -> SourceSpan {
    let last = range.end().column().checked_sub(1);
    let end = last.and_then(|column| SourcePosition::new(range.end().line(), column).ok());
    SourceSpan::new(file, range.start(), end)
}

fn unknown_choice(id: &str, span: SourceSpan, closest: Option<&str>) -> Diagnostic {
    let diagnostic = project::UNKNOWN_FIXTURE_CHOICE.error(
        format!("the dialogue has no choice `{id}`"),
        span,
        arguments::ChoiceId {
            choice_id: id.to_owned(),
        },
    );
    match closest {
        Some(closest) => diagnostic.with_help_presentation(
            project::UNKNOWN_FIXTURE_CHOICE_SUGGESTION.presentation(arguments::Suggestion {
                suggestion: closest.to_owned(),
            }),
        ),
        None => diagnostic,
    }
}

fn outside_scene(
    id: &str,
    scene: &ProjectScene,
    span: SourceSpan,
    header: &StableIdSummary,
) -> Diagnostic {
    let diagnostic = project::FIXTURE_CHOICE_OUTSIDE_SCENE.error(
        format!("scene `{}` never reaches choice `{id}`", scene.id),
        span,
        arguments::ChoiceIdSceneId {
            choice_id: id.to_owned(),
            scene_id: scene.id.clone(),
        },
    );
    match header.source_id_span() {
        Some(offered) => diagnostic.with_related_presentations([
            project::FIXTURE_CHOICE_RELATED.related(offered.clone(), ())
        ]),
        None => diagnostic,
    }
}
