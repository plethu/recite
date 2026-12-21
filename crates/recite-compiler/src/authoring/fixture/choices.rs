use std::collections::{BTreeMap, BTreeSet};

use recite_core::ast::{Choice, Line, Statement};
use recite_core::{BlockId, DocumentKey, SourceSpan};

use super::super::{AuthoringQuery, StableIdKind};
use super::check::BlockLinks;

/// A choice as the dialogue offers it, for tools that show one by more than its ID.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct OfferedChoice {
    pub id: String,
    pub text: String,
    /// The line it answers, unless its block opens with choices.
    pub line: Option<String>,
    pub block: BlockId,
    pub document: DocumentKey,
    /// The `@id` field.
    pub span: SourceSpan,
}

impl AuthoringQuery<'_> {
    /// The choices a scene starting at block `start` could offer, or every choice without one, in
    /// source order.
    #[must_use]
    pub fn choices_from(&self, start: Option<&str>) -> Vec<OfferedChoice> {
        let links = BlockLinks::new(self);
        let reached = start.and_then(|start| links.reachable_from(start));
        self.offered(|block, _| {
            reached
                .as_ref()
                .is_none_or(|reached| reached.contains(block))
        })
    }

    /// The choices with `ids`. An ID two choices share gives the first.
    #[must_use]
    pub fn choices_named(&self, ids: &BTreeSet<&str>) -> BTreeMap<String, OfferedChoice> {
        let mut named = BTreeMap::new();
        for choice in self.offered(|_, id| ids.contains(id)) {
            named.entry(choice.id.clone()).or_insert(choice);
        }
        named
    }

    fn offered(&self, wanted: impl Fn(&BlockId, &str) -> bool) -> Vec<OfferedChoice> {
        let mut found = Vec::new();
        for document in self.documents() {
            let any = document.summary().stable_ids().iter().any(|stable| {
                stable.kind() == StableIdKind::Choice
                    && stable
                        .source_id()
                        .stable_id()
                        .is_some_and(|id| wanted(stable.enclosing_block(), id.as_str()))
            });
            let Some(file) = any.then(|| self.lowered(document.key())).flatten() else {
                continue;
            };
            for block in &file.blocks {
                let mut walk = Walk {
                    block: &block.id,
                    document: document.key(),
                    wanted: &wanted,
                    found: &mut found,
                };
                walk.statements(&block.statements, None);
            }
        }
        found
    }
}

struct Walk<'walk, Wanted> {
    block: &'walk BlockId,
    document: &'walk DocumentKey,
    wanted: &'walk Wanted,
    found: &'walk mut Vec<OfferedChoice>,
}

impl<Wanted: Fn(&BlockId, &str) -> bool> Walk<'_, Wanted> {
    fn statements<'ast>(&mut self, statements: &'ast [Statement], mut line: Option<&'ast Line>) {
        for statement in statements {
            match statement {
                Statement::Line(said) => {
                    line = Some(said);
                    self.statements(&said.statements, line);
                }
                Statement::Choice(choice) => {
                    self.choice(choice, line);
                    self.statements(&choice.statements, None);
                }
                Statement::If(branch) => {
                    self.statements(&branch.then_statements, line);
                    self.statements(&branch.else_statements, line);
                }
                Statement::Match(branch) => {
                    for arm in &branch.arms {
                        self.statements(&arm.statements, line);
                    }
                }
                Statement::Divert(_) | Statement::Effect(_) | Statement::Comment(_) => {}
            }
        }
    }

    fn choice(&mut self, choice: &Choice, line: Option<&Line>) {
        let (Some(id), Some(span)) = (choice.source_id.stable_id(), &choice.source_id_span) else {
            return;
        };
        if (self.wanted)(self.block, id.as_str()) {
            self.found.push(OfferedChoice {
                id: id.as_str().to_owned(),
                text: choice.source_text.text.clone(),
                line: line.map(|line| line.source_text.text.clone()),
                block: self.block.clone(),
                document: self.document.clone(),
                span: span.clone(),
            });
        }
    }
}
