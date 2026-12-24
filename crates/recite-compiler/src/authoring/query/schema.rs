#[path = "schema/arguments.rs"]
mod arguments;
#[path = "schema/dialogue.rs"]
mod dialogue;
#[path = "schema/inputs.rs"]
mod inputs;
#[path = "schema/markup.rs"]
mod markup;
#[path = "schema/metadata.rs"]
mod metadata;
#[path = "schema/metadata_context.rs"]
mod metadata_context;
#[path = "schema/projection.rs"]
mod projection;

use recite_core::{
    DocumentKey, SourceLineIndex, SourceSpan,
    schema::{MetadataDomainDefinition, MetadataTarget, ProjectSchema},
};

use super::super::snapshot::{AuthoringSnapshot, DocumentSnapshot};
use super::context::Site;
use super::types::{
    BlockTarget, CompletionCandidate, CompletionCandidateKind, QueryClass, QueryResult,
    QueryUnavailableReason,
};

pub(super) fn complete_site(
    snapshot: &AuthoringSnapshot,
    key: &DocumentKey,
    document: &DocumentSnapshot,
    site: Site,
) -> QueryResult<Vec<CompletionCandidate>> {
    let (span, kind) = site_span_kind(&site);
    let mut candidates = Vec::new();
    let mut unavailable = Vec::new();
    match (site, &snapshot.schema) {
        (Site::Blocks { target, .. }, _) => {
            let target = match target {
                BlockTarget::Local => None,
                BlockTarget::Qualified(target) => Some(target),
                BlockTarget::InvalidQualified { .. } => return QueryResult::NoMatch,
            };
            dialogue::block_candidates(
                snapshot,
                key,
                target.as_ref(),
                document,
                &span,
                &mut candidates,
                &mut unavailable,
            );
        }
        (_, None) => {
            return QueryResult::unavailable(QueryUnavailableReason::Incomplete(
                QueryClass::Schema,
            ));
        }
        (Site::Speakers(_), Some(schema)) => {
            metadata::speaker_candidates(schema, kind, &span, &mut candidates);
        }
        (Site::MetadataKey { target, .. }, Some(schema)) => {
            metadata::key_candidates(schema, kind, target, &span, &mut candidates);
        }
        (
            Site::MetadataValue {
                key: metadata_key,
                token,
                target,
                ..
            },
            Some(schema),
        ) => metadata::value_candidates(
            schema,
            document.source_index(),
            &metadata_key,
            target,
            &token,
            &mut unavailable,
            &mut candidates,
        ),
        (Site::Conditions { .. }, Some(schema)) => {
            metadata::condition_candidates(schema, kind, &span, &mut candidates);
        }
        (Site::Effects(_), Some(schema)) => {
            metadata::effect_candidates(schema, kind, &span, &mut candidates);
        }
        (Site::ArgumentName { call, .. }, Some(schema)) => {
            arguments::name_candidates(schema, &call, &span, &mut candidates);
        }
        (Site::ArgumentValue { .. }, Some(_)) => return QueryResult::NoMatch,
        (Site::AvailabilityReasons { .. }, Some(schema)) => {
            metadata::reason_candidates(schema, kind, &span, &mut candidates);
        }
        (Site::Inputs { slot, .. }, Some(schema)) => {
            inputs::candidates(schema, slot, &span, &mut candidates);
        }
        (Site::Markup { closes, .. }, Some(schema)) => {
            markup::candidates(schema, closes, &span, &mut candidates);
        }
    }
    sort_candidates(&mut candidates);
    result(candidates, unavailable)
}

pub(super) fn contextual_metadata_context(
    schema: &ProjectSchema,
    source: &SourceLineIndex,
    key: &str,
    line_number: u32,
    target: MetadataTarget,
) -> Option<String> {
    let domain_name = schema.metadata.get(key)?.domain.as_ref()?;
    let MetadataDomainDefinition::Contextual(domain) = schema.metadata_domains.get(domain_name)?
    else {
        return None;
    };
    match metadata_context::resolve_selector(source, &domain.selector, line_number, target) {
        metadata_context::SelectorResolution::Value(value) => Some(value.to_owned()),
        metadata_context::SelectorResolution::Missing
        | metadata_context::SelectorResolution::Malformed => None,
    }
}

fn sort_candidates(candidates: &mut [CompletionCandidate]) {
    candidates.sort_by(|left, right| {
        left.name()
            .cmp(right.name())
            .then_with(|| candidate_kind_rank(left.kind()).cmp(&candidate_kind_rank(right.kind())))
    });
}

fn result(
    candidates: Vec<CompletionCandidate>,
    unavailable: Vec<QueryUnavailableReason>,
) -> QueryResult<Vec<CompletionCandidate>> {
    if unavailable.is_empty() {
        QueryResult::Ready(candidates)
    } else {
        QueryResult::partial(candidates, unavailable)
    }
}

fn candidate_kind_rank(kind: CompletionCandidateKind) -> u8 {
    match kind {
        CompletionCandidateKind::Block => 0,
        CompletionCandidateKind::Speaker => 1,
        CompletionCandidateKind::MetadataKey => 2,
        CompletionCandidateKind::MetadataValue => 3,
        CompletionCandidateKind::Condition => 4,
        CompletionCandidateKind::Effect => 5,
        CompletionCandidateKind::AvailabilityReason => 6,
        CompletionCandidateKind::ProjectionQuery => 7,
        CompletionCandidateKind::ProjectionProjector => 8,
        CompletionCandidateKind::ProjectionInput => 9,
        CompletionCandidateKind::ProjectionQueryResult => 10,
        CompletionCandidateKind::ProjectionOutput => 11,
        CompletionCandidateKind::ProjectionLabel => 12,
        CompletionCandidateKind::Input => 13,
        CompletionCandidateKind::ArgumentName => 14,
        CompletionCandidateKind::Markup => 15,
    }
}

pub(super) fn explicit_projection_candidates(
    schema: &recite_core::schema::ProjectSchema,
    projector: &str,
    span: &SourceSpan,
) -> Vec<CompletionCandidate> {
    let mut candidates = Vec::new();
    projection::candidates(schema, Some(projector), span, &mut candidates);
    candidates.sort_by(|left, right| {
        left.name()
            .cmp(right.name())
            .then_with(|| candidate_kind_rank(left.kind()).cmp(&candidate_kind_rank(right.kind())))
    });
    candidates
}

fn site_span_kind(site: &Site) -> (SourceSpan, CompletionCandidateKind) {
    match site {
        Site::Blocks { token, .. } => (token.clone(), CompletionCandidateKind::Block),
        Site::Speakers(span) => (span.clone(), CompletionCandidateKind::Speaker),
        Site::MetadataKey { span, .. } => (span.clone(), CompletionCandidateKind::MetadataKey),
        Site::MetadataValue { token, .. } => {
            (token.clone(), CompletionCandidateKind::MetadataValue)
        }
        Site::Conditions { span, .. } => (span.clone(), CompletionCandidateKind::Condition),
        Site::Effects(span) => (span.clone(), CompletionCandidateKind::Effect),
        Site::ArgumentName { span, .. } | Site::ArgumentValue { span, .. } => {
            (span.clone(), CompletionCandidateKind::ArgumentName)
        }
        Site::AvailabilityReasons { token, .. } => {
            (token.clone(), CompletionCandidateKind::AvailabilityReason)
        }
        Site::Inputs { token, .. } => (token.clone(), CompletionCandidateKind::Input),
        Site::Markup { token, .. } => (token.clone(), CompletionCandidateKind::Markup),
    }
}
