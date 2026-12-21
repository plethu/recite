use std::fmt;

use recite_core::compiled::{CompiledDialogue, CompiledStatementKind};
use recite_core::{ChoiceId, SourceSpan};

/// Why a fixture's `[dialogue] choices` could not carry a run through a prompt or to its end.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplyFailure {
    NotOffered {
        prompt: PromptSite,
        reply: ChoiceId,
        /// The prompt that does offer it; none when the dialogue has no such choice.
        offered_at: Option<SourceSpan>,
    },
    /// The next reply is one of the prompt's choices, but its requirement failed on this visit.
    Unavailable {
        prompt: PromptSite,
        reply: ChoiceId,
    },
    /// The list ended before the scene did, after `listed` replies for this prompt.
    UsedUp {
        prompt: PromptSite,
        listed: usize,
    },
    LeftOver {
        replies: Vec<ChoiceId>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PromptSite {
    pub location: SourceSpan,
    pub choices: Vec<ChoiceId>,
}

impl PromptSite {
    #[must_use]
    pub fn offering(asset: &CompiledDialogue, choice: &ChoiceId) -> Option<Self> {
        let lookup = asset.choice_lookup.as_slice();
        let entry = lookup
            .binary_search_by(|entry| entry.id.as_str().cmp(choice.as_str()))
            .ok()?;
        let row = lookup[entry].index.as_u32();
        asset.statements.iter().find_map(|statement| {
            let CompiledStatementKind::Prompt { choices, .. } = &statement.kind else {
                return None;
            };
            let start = choices.start.as_u32();
            let end = start.checked_add(choices.len)?;
            if !(start..end).contains(&row) {
                return None;
            }
            let location = asset
                .source_maps
                .get(statement.source_map.as_u32() as usize)?;
            Some(Self {
                location: location.span.clone(),
                choices: asset
                    .choices
                    .get(start as usize..end as usize)?
                    .iter()
                    .map(|choice| choice.id.clone())
                    .collect(),
            })
        })
    }

    #[must_use]
    pub fn at(&self) -> String {
        at(&self.location)
    }

    #[must_use]
    pub fn offers(&self) -> String {
        quoted(&self.choices)
    }
}

impl ReplyFailure {
    /// `offered_at` as a file and line, or the line alone when it is in the prompt's own file.
    #[must_use]
    pub fn elsewhere(prompt: &PromptSite, offered_at: &SourceSpan) -> String {
        if prompt.location.file == offered_at.file {
            format!(":{}", offered_at.start.line())
        } else {
            at(offered_at)
        }
    }
}

impl fmt::Display for ReplyFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOffered {
                prompt,
                reply,
                offered_at,
            } => {
                write!(
                    formatter,
                    "at {} the next reply should be one of {}; the fixture lists `{reply}`, which ",
                    prompt.at(),
                    prompt.offers()
                )?;
                match offered_at {
                    Some(span) => write!(
                        formatter,
                        "belongs to the prompt at {}",
                        Self::elsewhere(prompt, span)
                    ),
                    None => write!(formatter, "the dialogue doesn't have"),
                }
            }
            Self::Unavailable { prompt, reply } => write!(
                formatter,
                "at {} the fixture lists `{reply}`, which isn't available on this visit",
                prompt.at()
            ),
            Self::UsedUp { prompt, listed: 0 } => write!(
                formatter,
                "at {} the next reply should be one of {}, but the fixture lists no more",
                prompt.at(),
                prompt.offers()
            ),
            Self::UsedUp { prompt, listed } => write!(
                formatter,
                "at {} the next reply should be one of {}; the prompt was reached again, but the fixture lists only {} for it",
                prompt.at(),
                prompt.offers(),
                counted(*listed)
            ),
            Self::LeftOver { replies } => write!(
                formatter,
                "the scene ended before the fixture used {}",
                quoted(replies)
            ),
        }
    }
}

fn counted(listed: usize) -> String {
    if listed == 1 {
        "1 reply".to_owned()
    } else {
        format!("{listed} replies")
    }
}

fn at(span: &SourceSpan) -> String {
    format!("{}:{}", span.file, span.start.line())
}

#[must_use]
pub fn quoted(ids: &[ChoiceId]) -> String {
    ids.iter()
        .map(|id| format!("`{id}`"))
        .collect::<Vec<_>>()
        .join(", ")
}
