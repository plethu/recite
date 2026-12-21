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

/// Checks fixtures against one state of the dialogue, reading that dialogue once however many
/// fixtures there are.
pub struct FixtureChecker<'dialogue> {
    choices: BTreeMap<&'dialogue str, &'dialogue StableIdSummary>,
    links: BlockLinks<'dialogue>,
    reached: BTreeMap<String, Option<BTreeSet<&'dialogue BlockId>>>,
}

impl AuthoringQuery<'_> {
    /// `None` while any of the project's dialogue is missing or doesn't parse, since that could be
    /// where a choice is.
    #[must_use]
    pub fn fixture_checker(&self) -> Option<FixtureChecker<'_>> {
        let read_whole = |class| {
            self.documents()
                .iter()
                .all(|document| document.participation().completeness(class).is_complete())
        };
        let complete = self.project_complete
            && [AstStructure, StableIds, BlockDefinitions, BlockReferences]
                .into_iter()
                .all(read_whole);
        complete.then(|| FixtureChecker {
            choices: self
                .documents()
                .iter()
                .flat_map(|document| document.summary().stable_ids())
                .filter(|stable| stable.kind() == StableIdKind::Choice)
                .filter_map(|stable| Some((stable.source_id().stable_id()?.as_str(), stable)))
                .collect(),
            links: BlockLinks::new(self),
            reached: BTreeMap::new(),
        })
    }
}

impl FixtureChecker<'_> {
    /// The choices listed in `fixture` that no run of `scene` could take. `file` is the name its
    /// diagnostics carry.
    #[must_use]
    pub fn check(
        &mut self,
        file: &str,
        fixture: &FixtureSource,
        scene: Option<&ProjectScene>,
    ) -> Vec<Diagnostic> {
        if fixture.choices().is_empty() {
            return Vec::new();
        }
        if let Some(scene) = scene
            && !self.reached.contains_key(&scene.block)
        {
            let reached = self.links.reachable_from(&scene.block);
            self.reached.insert(scene.block.clone(), reached);
        }
        let reached =
            scene.and_then(|scene| Some((scene, self.reached.get(&scene.block)?.as_ref()?)));
        let mut names = None;
        let mut diagnostics = Vec::new();
        for choice in fixture
            .choices()
            .iter()
            .filter(|choice| !choice.id.is_empty())
        {
            let span = span(file, choice.range);
            let Some(header) = self.choices.get(choice.id.as_str()) else {
                let names = names.get_or_insert_with(|| Names::new(self.choices.keys().copied()));
                diagnostics.push(unknown_choice(&choice.id, span, names.closest(&choice.id)));
                continue;
            };
            if let Some((scene, reached)) = reached
                && !reached.contains(header.enclosing_block())
            {
                diagnostics.push(outside_scene(&choice.id, scene, span, header));
            }
        }
        diagnostics
    }
}

/// The blocks each block's diverts lead to.
pub(super) struct BlockLinks<'dialogue>(BTreeMap<&'dialogue BlockId, Vec<&'dialogue BlockId>>);

impl<'dialogue> BlockLinks<'dialogue> {
    pub(super) fn new(query: &'dialogue AuthoringQuery<'_>) -> Self {
        let mut links = BTreeMap::<_, Vec<_>>::new();
        for document in query.documents() {
            let summary = document.summary();
            let blocks = summary.blocks();
            for block in blocks {
                links.entry(block.id()).or_default();
            }
            for reference in summary.block_references() {
                let after =
                    blocks.partition_point(|block| block.span().start <= reference.span().start);
                if let Some(block) = after.checked_sub(1).and_then(|index| blocks.get(index)) {
                    links
                        .entry(block.id())
                        .or_default()
                        .push(reference.block_id());
                }
            }
        }
        Self(links)
    }

    /// The blocks a run from `start` could enter, whichever way its conditions go. `None` when no
    /// block has that name.
    pub(super) fn reachable_from(&self, start: &str) -> Option<BTreeSet<&'dialogue BlockId>> {
        let start = BlockId::new(start).ok()?;
        let (start, _) = self.0.get_key_value(&start)?;
        let mut reached = BTreeSet::new();
        let mut pending = vec![*start];
        while let Some(block) = pending.pop() {
            if reached.insert(block) {
                pending.extend(self.0.get(block).into_iter().flatten().copied());
            }
        }
        Some(reached)
    }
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
