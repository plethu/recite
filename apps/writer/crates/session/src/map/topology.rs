//! Prose refreshes content; ordered connections and saved placement own geometry.
use super::{
    layout::{self, HEIGHT, Node, WIDTH},
    placement,
    routing::{self, Route},
};
use recite_writer_model::{SceneLink, ScriptBlock};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Deref,
    sync::Arc,
};

/// A beat's card, by its place in source order. Repeated beat names keep a card each.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct NodeIndex(usize);

impl NodeIndex {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }
    pub const fn index(self) -> usize {
        self.0
    }
}

/// A link between beats, by its place in source order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct LinkIndex(usize);

impl LinkIndex {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }
    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Clone, PartialEq)]
pub struct Topology {
    pub blocks: Arc<[ScriptBlock]>,
    pub links: Vec<SceneLink>,
    geometry: Arc<Geometry>,
}

#[derive(PartialEq)]
pub struct Geometry {
    positions: placement::Positions,
    pub ids: BTreeMap<String, NodeIndex>,
    pub adjacency: Vec<Vec<NodeIndex>>,
    pub incident: Vec<Vec<LinkIndex>>,
    pub nodes: Arc<[Node]>,
    pub routes: Vec<Option<Route>>,
    pub bounds: (f32, f32, f32, f32),
    pub entry: Option<(f32, f32, f32)>,
    pub endings: BTreeSet<String>,
}
impl Deref for Topology {
    type Target = Geometry;
    fn deref(&self) -> &Self::Target {
        &self.geometry
    }
}

impl Topology {
    pub fn block(&self, index: NodeIndex) -> &ScriptBlock {
        &self.blocks[index.0]
    }

    pub fn node(&self, index: NodeIndex) -> &Node {
        &self.nodes[index.0]
    }

    pub fn link(&self, index: LinkIndex) -> &SceneLink {
        &self.links[index.0]
    }

    pub fn route(&self, index: LinkIndex) -> Option<&Route> {
        self.routes[index.0].as_ref()
    }

    pub fn node_indices(&self) -> impl Iterator<Item = NodeIndex> + use<> {
        (0..self.nodes.len()).map(NodeIndex)
    }

    pub fn link_indices(&self) -> impl Iterator<Item = LinkIndex> + use<> {
        (0..self.links.len()).map(LinkIndex)
    }

    pub fn new(blocks: Arc<[ScriptBlock]>, saved: &placement::Positions) -> Self {
        let links = recite_writer_model::scene_links(&blocks);
        let geometry = Arc::new(Geometry::new(&blocks, &links, saved));
        Self {
            blocks,
            links,
            geometry,
        }
    }

    pub fn refresh(
        blocks: Arc<[ScriptBlock]>,
        saved: &placement::Positions,
        previous: Option<&Self>,
    ) -> Self {
        if previous.is_none() {
            return Self::new(blocks, saved);
        }
        let links = recite_writer_model::scene_links(&blocks);
        let geometry = previous
            .filter(|old| old.same_shape(&blocks, &links, saved))
            .map_or_else(
                || Arc::new(Geometry::new(&blocks, &links, saved)),
                |old| old.geometry.clone(),
            );
        Self {
            blocks,
            links,
            geometry,
        }
    }

    fn same_shape(
        &self,
        blocks: &[ScriptBlock],
        links: &[SceneLink],
        saved: &placement::Positions,
    ) -> bool {
        self.positions.len() == saved.len()
            && self
                .positions
                .iter()
                .zip(saved)
                .all(|((old_key, old), (new_key, new))| {
                    old_key == new_key
                        && old.0.to_bits() == new.0.to_bits()
                        && old.1.to_bits() == new.1.to_bits()
                })
            && self.blocks.len() == blocks.len()
            && self.blocks.iter().zip(blocks).all(|(old, new)| {
                old.id == new.id
                    && old.is_default == new.is_default
                    && (saved.is_empty() || placement::card_key(old) == placement::card_key(new))
            })
            && self.links.len() == links.len()
            && self.links.iter().zip(links).all(|(old, new)| {
                old.origin == new.origin
                    && old.destination == new.destination
                    && old.returning == new.returning
            })
    }
}

impl Geometry {
    fn new(blocks: &[ScriptBlock], links: &[SceneLink], saved: &placement::Positions) -> Self {
        let ids: BTreeMap<_, _> = blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id.clone(), NodeIndex(i)))
            .collect();
        let mut adjacency = vec![Vec::new(); blocks.len()];
        let mut incident = vec![Vec::new(); blocks.len()];
        for (index, link) in links.iter().enumerate() {
            let index = LinkIndex(index);
            if let Some(&from) = ids.get(&link.origin) {
                incident[from.0].push(index);
            }
            if let Some(&to) = ids.get(&link.destination)
                && link.origin != link.destination
            {
                incident[to.0].push(index);
            }
            if let (Some(&from), Some(&to)) = (ids.get(&link.origin), ids.get(&link.destination)) {
                adjacency[from.0].push(to);
                adjacency[to.0].push(from);
            }
        }
        let mut nodes = layout::layout(blocks, links, WIDTH);
        let entry = nodes
            .get(blocks.iter().position(|b| b.is_default).unwrap_or(0))
            .map(|n| (n.x, n.y, n.width));
        for (block, node) in blocks.iter().zip(&mut nodes) {
            if let Some(&(x, y)) = saved.get(&placement::card_key(block)) {
                node.x = x;
                node.y = y;
            }
        }
        let routes = routing::routes(blocks, &nodes, links);
        let left = nodes
            .iter()
            .map(|n| n.x)
            .chain(routes.iter().flatten().map(|r| r.bounds.0))
            .fold(WIDTH, f32::min);
        let top = routes
            .iter()
            .flatten()
            .map(|r| r.bounds.1)
            .fold(0., f32::min);
        let right = nodes
            .iter()
            .map(|n| n.x + n.width)
            .chain(routes.iter().flatten().map(|r| r.bounds.0 + r.bounds.2))
            .fold(1., f32::max);
        let bottom = nodes
            .iter()
            .map(|n| n.y + HEIGHT)
            .chain(routes.iter().flatten().map(|r| r.bounds.1 + r.bounds.3))
            .fold(1., f32::max);
        let endings = links
            .iter()
            .filter(|l| l.destination == "END")
            .map(|l| l.origin.clone())
            .collect();
        Self {
            positions: saved.clone(),
            ids,
            adjacency,
            incident,
            nodes: nodes.into(),
            routes,
            bounds: (left, top, right - left, bottom - top),
            entry,
            endings,
        }
    }
}

/// Screen distance beyond each viewport edge that stays mounted and drawn.
///
/// Native clients may translate retained content by up to this distance before
/// committing the camera, without exposing an unmounted edge.
pub const OVERSCAN: f32 = 160.;

pub fn visible(
    bounds: (f32, f32, f32, f32),
    camera: super::camera::Camera,
    size: (f32, f32),
) -> bool {
    let (x, y, w, h) = bounds;
    x * camera.zoom + camera.x <= size.0 + OVERSCAN
        && (x + w) * camera.zoom + camera.x >= -OVERSCAN
        && y * camera.zoom + camera.y <= size.1 + OVERSCAN
        && (y + h) * camera.zoom + camera.y >= -OVERSCAN
}

#[cfg(test)]
mod tests;
