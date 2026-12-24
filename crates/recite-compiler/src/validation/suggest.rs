//! The closest known name to a misspelt one, for "did you mean" help.
//!
//! The choice is deterministic: the smallest edit distance within a bound that grows with the
//! name's length, ties broken by name order, and nothing when no candidate is close enough to be a
//! plausible typo.
//!
//! A file can declare thousands of names and reference thousands of missing ones, so names are
//! held in a trie and searched with one Levenshtein row per trie node. Names sharing a prefix share
//! its rows, and a subtree is skipped once its row exceeds the bound, because no extension of that
//! prefix can come closer. A name far from every candidate is rejected after a few nodes.

use super::lookalike::Lookalikes;

/// A known name to offer in place of an unknown one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NameSuggestion<'c> {
    /// Spelled almost the same.
    Similar(&'c str),
    /// Reads the same on screen.
    LooksTheSame(&'c str),
}

/// Candidate names indexed for repeated "did you mean" lookups.
pub(crate) struct Names<'c> {
    nodes: Vec<Node<'c>>,
    lookalikes: Lookalikes<'c>,
}

#[derive(Default)]
struct Node<'c> {
    edge: char,
    children: Vec<usize>,
    name: Option<&'c str>,
}

impl<'c> Names<'c> {
    pub(crate) fn new(names: impl IntoIterator<Item = &'c str>) -> Self {
        let mut nodes = vec![Node::default()];
        for name in names {
            let mut node = 0;
            for edge in name.chars() {
                node = match nodes[node]
                    .children
                    .iter()
                    .copied()
                    .find(|&child| nodes[child].edge == edge)
                {
                    Some(child) => child,
                    None => {
                        nodes.push(Node {
                            edge,
                            ..Node::default()
                        });
                        let child = nodes.len() - 1;
                        nodes[node].children.push(child);
                        child
                    }
                };
            }
            nodes[node].name = Some(name);
        }
        let lookalikes = Lookalikes::new(names_in(&nodes));
        Self { nodes, lookalikes }
    }

    /// The name most likely meant by `name`, when one is close enough.
    pub(crate) fn suggest(&self, name: &str) -> Option<NameSuggestion<'c>> {
        let lookalike = self.lookalikes.find(name, names_in(&self.nodes));
        lookalike
            .map(NameSuggestion::LooksTheSame)
            .or_else(|| self.search(name).0.map(NameSuggestion::Similar))
    }

    /// The closest name and how many trie nodes the search computed a row for.
    fn search(&self, name: &str) -> (Option<&'c str>, usize) {
        let target = name.chars().collect::<Vec<_>>();
        let bound = (target.len() / 3).max(1);
        let width = target.len() + 1;
        // Row `depth` holds the distances from the current depth-character prefix to each prefix
        // of `name`. A depth-first walk only overwrites rows deeper than any node still pending.
        let mut rows = Vec::new();
        let mut best: Option<(usize, &'c str)> = None;
        let mut visited = 0;
        let mut pending = vec![(0, 0)];
        while let Some((index, depth)) = pending.pop() {
            visited += 1;
            let node = &self.nodes[index];
            rows.resize(rows.len().max((depth + 1) * width), 0);
            let (above, row) = rows.split_at_mut(depth * width);
            let row = &mut row[..width];
            if depth == 0 {
                row.iter_mut()
                    .enumerate()
                    .for_each(|(column, cell)| *cell = column);
            } else {
                let previous = &above[(depth - 1) * width..];
                row[0] = depth;
                for (column, &target_char) in target.iter().enumerate() {
                    row[column + 1] = (previous[column] + usize::from(node.edge != target_char))
                        .min(previous[column + 1] + 1)
                        .min(row[column] + 1);
                }
            }
            if let Some(candidate) = node.name {
                let found = (row[target.len()], candidate);
                if (1..=bound).contains(&found.0) && best.is_none_or(|best| found < best) {
                    best = Some(found);
                }
            }
            let limit = best.map_or(bound, |(distance, _)| distance);
            if row.iter().any(|&distance| distance <= limit) {
                pending.extend(node.children.iter().map(|&child| (child, depth + 1)));
            }
        }
        (best.map(|(_, name)| name), visited)
    }
}

fn names_in<'n, 'c>(nodes: &'n [Node<'c>]) -> impl Iterator<Item = &'c str> + 'n {
    nodes.iter().filter_map(|node| node.name)
}

/// The candidate most likely meant by `name`, for a one-off lookup.
pub(crate) fn suggest<'c>(
    name: &str,
    candidates: impl IntoIterator<Item = &'c str>,
) -> Option<NameSuggestion<'c>> {
    Names::new(candidates).suggest(name)
}

#[cfg(test)]
mod tests;
