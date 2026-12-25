//! Names for passages and variables, and what has been reported about them.
use std::collections::BTreeSet;

use recite_core::SourceSpan;
use recite_core::ast::SourceFile;
use recite_core::markup::DeclaredTags;

use crate::export::names::{Grammar, Names};
use crate::export::{ExportIssue, ExportRequest, Finding};

/// Passages that Twee or a story format reads as something else.
const RESERVED: &[&str] = &[
    "PassageDone",
    "PassageFooter",
    "PassageHeader",
    "PassageReady",
    "StoryAuthor",
    "StoryBanner",
    "StoryCaption",
    "StoryData",
    "StoryDisplayTitle",
    "StoryIncludes",
    "StoryInit",
    "StoryInterface",
    "StoryMenu",
    "StorySettings",
    "StoryShare",
    "StorySubtitle",
    "StoryTitle",
];

const PASSAGE: Grammar = Grammar {
    starts: is_passage_character,
    continues: is_passage_character,
    start: '-',
    filler: '-',
};

const VARIABLE: Grammar = Grammar {
    starts: |character| character.is_ascii_alphabetic(),
    continues: |character| character.is_ascii_alphanumeric() || character == '_',
    start: 'v',
    filler: '_',
};

/// Whether a passage's name can have it. Twine takes nearly anything, but a link with one of these
/// has other meanings, such as `_name`, which Harlowe reads as a variable.
fn is_passage_character(character: char) -> bool {
    !character.is_control() && !r#"[]{}|<>\"_*$`#~"#.contains(character)
}

pub(super) struct Vocabulary {
    pub(super) declared_tags: DeclaredTags,
    pub(super) passages: Names,
    variables: Names,
    /// The passage that choices leading to the end go to.
    pub(super) end: String,
    shown_tags: BTreeSet<String>,
    shown_variables: BTreeSet<String>,
    pub(super) findings: Vec<Finding>,
}

impl Vocabulary {
    pub(super) fn new(request: &ExportRequest<'_>, sources: &[SourceFile]) -> Self {
        let mut passages =
            Names::new(RESERVED, PASSAGE).with_blocks(request, sources, |block| block);
        Self {
            declared_tags: request.schema.map(DeclaredTags::from).unwrap_or_default(),
            end: passages.take("END"),
            passages,
            variables: Names::new(&[], VARIABLE),
            shown_tags: BTreeSet::new(),
            shown_variables: BTreeSet::new(),
            findings: Vec::new(),
        }
    }

    pub(super) fn report(
        &mut self,
        issue: ExportIssue,
        span: &SourceSpan,
        detail: impl Into<String>,
    ) {
        self.findings.push(Finding {
            issue,
            span: span.clone(),
            detail: detail.into(),
        });
    }

    /// The variable for a placeholder, which is `$name` in the most used story formats.
    pub(super) fn variable(&mut self, name: &str, span: &SourceSpan) -> String {
        let variable = format!("${}", self.variables.of(name));
        if self.shown_variables.insert(variable.clone()) {
            let detail = format!("`{{{name}}}` is now `{variable}`, for your story to set.");
            self.report(ExportIssue::Changed, span, detail);
        }
        variable
    }

    pub(super) fn show_tag(&mut self, name: &str, span: &SourceSpan) {
        if self.shown_tags.insert(name.to_owned()) {
            let detail = format!("Twee treats the markup tag `[{name}]` as plain text.");
            self.report(ExportIssue::Changed, span, detail);
        }
    }
}
