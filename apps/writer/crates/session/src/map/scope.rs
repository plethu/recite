//! Large scenes open around the selected beat; omitted content stays explicit.
use super::{
    layout::HEIGHT,
    topology::{LinkIndex, NodeIndex, Topology},
};
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, PartialEq)]
pub struct Scope {
    pub members: BTreeSet<String>,
    pub node_indices: Vec<NodeIndex>,
    pub link_indices: Vec<LinkIndex>,
    pub bounds: (f32, f32, f32, f32),
}
pub fn nearby(graph: &Topology, selected: Option<&str>) -> Option<Scope> {
    let blocks = &graph.blocks;
    if blocks.len() <= 200 {
        return None;
    }
    let start = selected
        .and_then(|id| graph.ids.get(id).copied())
        .unwrap_or_default();
    let mut selected = BTreeSet::from([start]);
    let mut pending = VecDeque::from([start]);
    while let Some(index) = pending.pop_front() {
        for &next in &graph.adjacency[index.index()] {
            if selected.len() < 80 && selected.insert(next) {
                pending.push_back(next);
            }
        }
    }
    let members: BTreeSet<_> = selected
        .iter()
        .map(|i| graph.block(*i).id.clone())
        .collect();
    let mut boxes: Vec<_> = selected
        .iter()
        .map(|i| {
            let n = graph.node(*i);
            (n.x, n.y, n.width, HEIGHT)
        })
        .collect();
    let edges: BTreeSet<_> = selected
        .iter()
        .flat_map(|i| graph.incident[i.index()].iter().copied())
        .collect();
    let link_indices: Vec<_> = edges
        .into_iter()
        .filter(|index| {
            let link = graph.link(*index);
            members.contains(&link.origin) && members.contains(&link.destination)
        })
        .collect();
    boxes.extend(
        link_indices
            .iter()
            .filter_map(|index| graph.route(*index).map(|route| route.bounds)),
    );
    let (node_indices, link_indices) = if graph.ids.len() == blocks.len() {
        (selected.into_iter().collect(), link_indices)
    } else {
        // Malformed duplicate beat IDs retain the original membership-based
        // rendering, while bounds still describe the BFS neighbourhood above.
        (
            graph
                .node_indices()
                .filter(|index| members.contains(&graph.block(*index).id))
                .collect(),
            graph
                .link_indices()
                .filter(|index| {
                    let link = graph.link(*index);
                    members.contains(&link.origin) && members.contains(&link.destination)
                })
                .collect(),
        )
    };
    let left = boxes.iter().map(|b| b.0).fold(f32::INFINITY, f32::min);
    let top = boxes.iter().map(|b| b.1).fold(f32::INFINITY, f32::min);
    let right = boxes
        .iter()
        .map(|b| b.0 + b.2)
        .fold(f32::NEG_INFINITY, f32::max);
    let bottom = boxes
        .iter()
        .map(|b| b.1 + b.3)
        .fold(f32::NEG_INFINITY, f32::max);
    Some(Scope {
        members,
        node_indices,
        link_indices,
        bounds: (left, top, right - left, bottom - top),
    })
}

#[cfg(test)]
mod tests;
