//! Nodes that Yarn Spinner chooses with `when:`.
//!
//! Each becomes a block that nothing jumps to, as its lines aren't always played. The block that
//! has their title leaves the choice to the author.
use std::collections::BTreeMap;

use super::lower::{self, Place, comment};
use super::syntax::{Header, Node, Script};
use super::todo::todo;
use super::{Importer, Problem};
use crate::ImportError;
use crate::diagnostics::ImportIssue;
use crate::dialogue::statements::Statement as Record;
use crate::dialogue::{BlockRecord, Origin};

/// What a `when:` says for a node that can always be chosen.
const ALWAYS: &str = "always";

impl<'a> Node<'a> {
    pub(super) fn conditions(&self) -> impl Iterator<Item = &Header<'a>> {
        self.headers.iter().filter(|header| header.key == "when")
    }
}

/// The nodes of a script by title.
pub(super) struct Groups<'n, 's> {
    nodes: BTreeMap<&'s str, Vec<&'n Node<'s>>>,
    /// Where the block that chooses is, for each title that has one.
    choosers: BTreeMap<&'s str, usize>,
}

impl<'n, 's> Groups<'n, 's> {
    pub(super) fn new(script: &'n Script<'s>) -> Self {
        let mut nodes = BTreeMap::<_, Vec<_>>::new();
        for node in &script.nodes {
            nodes.entry(node.title).or_default().push(node);
        }
        // Without a condition on each, two nodes with a title are a mistake.
        nodes.retain(|_, nodes| {
            let is_choice = nodes.len() > 1
                || nodes
                    .iter()
                    .flat_map(|node| node.conditions())
                    .any(|condition| condition.value != ALWAYS);
            is_choice && nodes.iter().all(|node| node.conditions().next().is_some())
        });
        Self {
            nodes,
            choosers: BTreeMap::new(),
        }
    }

    pub(super) fn has(&self, node: &Node<'_>) -> bool {
        self.nodes.contains_key(node.title)
    }

    /// Adds the blocks for `node`, which is in a group.
    pub(super) fn add(
        &mut self,
        importer: &mut Importer<'_, '_>,
        place: Place<'_>,
        node: &'n Node<'s>,
        blocks: &mut Vec<BlockRecord<'static>>,
    ) -> Result<(), ImportError> {
        let title = importer.project.blocks.local(place.file, node.title);
        let id = importer.project.blocks.unused(&title);
        let chooser = match self.choosers.get(node.title) {
            Some(chooser) => *chooser,
            None => {
                self.choosers.insert(node.title, blocks.len());
                blocks.push(lower::block_of(title, place, node, Vec::new())?);
                blocks.len() - 1
            }
        };
        for condition in node.conditions() {
            let detail = "Recite can't choose between nodes with `when:`.";
            let problem = Problem::new(condition.at, detail);
            importer.report(ImportIssue::Unsupported, place.file, "held_back", &problem)?;
            let todo = todo(place, &[condition.at])?;
            blocks[chooser].statements.push(todo);
        }
        blocks[chooser]
            .statements
            .push(comment(&format!("-> {id}")));
        let mut added = importer.node(place.file, id, node)?;
        if let Some(BlockRecord {
            origin: Origin::Text { original_id, .. },
            ..
        }) = added.first_mut()
        {
            *original_id = None;
        }
        blocks.append(&mut added);
        Ok(())
    }

    /// Ends each block that chooses.
    pub(super) fn finish(self, blocks: &mut [BlockRecord<'static>]) {
        for chooser in self.choosers.into_values() {
            let end = Record::Jump { target: None };
            blocks[chooser].statements.push(end);
        }
    }
}
