//! Geometric routes have independent ports and lanes; they never classify story flow.
use super::layout::{HEIGHT, Node};
use recite_writer_model::{SceneLink, ScriptBlock};

#[derive(Clone, PartialEq)]
pub struct Route {
    pub path: String,
    pub arrow: String,
    pub bounds: (f32, f32, f32, f32),
    /// Anchor on the connection, in world coordinates.
    pub label: (f32, f32),
}
pub fn routes(blocks: &[ScriptBlock], nodes: &[Node], links: &[SceneLink]) -> Vec<Option<Route>> {
    let right = nodes.iter().map(|n| n.x + n.width).fold(0., f32::max) + 24.;
    let ids: std::collections::BTreeMap<_, _> = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id.as_str(), i))
        .collect();
    let mut outgoing = std::collections::BTreeMap::new();
    let mut incoming = std::collections::BTreeMap::new();
    let slots: Vec<_> = links
        .iter()
        .map(|link| {
            let out = outgoing.entry(link.origin.as_str()).or_insert(0usize);
            let out_slot = *out;
            *out += 1;
            let into = incoming.entry(link.destination.as_str()).or_insert(0usize);
            let in_slot = *into;
            *into += 1;
            (out_slot, in_slot)
        })
        .collect();
    let mut lane = 0;
    // Side routes into one beat share a single port near the rail and draw one arrowhead.
    let mut side_arrows = std::collections::BTreeSet::new();
    links
        .iter()
        .zip(slots)
        .map(|(link, (out_slot, in_slot))| {
            let from = &nodes[*ids.get(link.origin.as_str())?];
            let to = &nodes[*ids.get(link.destination.as_str())?];
            let outgoing = outgoing[link.origin.as_str()];
            let incoming = incoming[link.destination.as_str()];
            let x1 =
                from.x + from.width * super::length(out_slot + 1) / super::length(outgoing + 1);
            let y1 = from.y + HEIGHT;
            let y2 = to.y;
            let side = link.returning || y2 <= y1 || y2 - y1 > 120.;
            let x2 = if side {
                to.x + to.width - 16.
            } else {
                to.x + to.width * super::length(in_slot + 1) / super::length(incoming + 1)
            };
            let rail = if side {
                // Lanes pack tightly beside the rail column so returns stop just past the cards.
                let x = right + super::length(lane) * 6.;
                lane += 1;
                x
            } else {
                x1
            };
            let lead = 16. + super::length(out_slot) * 8.;
            let approach = if side {
                16.
            } else {
                16. + super::length(in_slot) * 8.
            };
            let arrow = !side || side_arrows.insert(link.destination.as_str());
            let path = if side {
                format!(
                    "M{x1} {y1} L{x1} {} L{rail} {} L{rail} {} L{x2} {} L{x2} {y2}",
                    y1 + lead,
                    y1 + lead,
                    y2 - approach,
                    y2 - approach
                )
            } else {
                format!(
                    "M{x1} {y1} C{x1} {} {x2} {} {x2} {y2}",
                    f32::midpoint(y1, y2),
                    f32::midpoint(y1, y2)
                )
            };
            let left = x1.min(x2) - 5.;
            let top = y1.min(y2) - approach - 5.;
            let width = rail.max(x1).max(x2) - left + 5.;
            let height = y1.max(y2) + lead - top + 5.;
            Some(Route {
                path,
                arrow: if arrow {
                    format!(
                        "M{} {} L{x2} {y2} L{} {}",
                        x2 - 3.,
                        y2 - 5.,
                        x2 + 3.,
                        y2 - 5.
                    )
                } else {
                    String::new()
                },
                bounds: (left, top, width, height),
                label: if side {
                    (rail, (y1 + lead + y2 - approach) / 2.)
                } else {
                    // For these symmetric cubic controls, t=0.5 is the endpoint midpoint.
                    (f32::midpoint(x1, x2), f32::midpoint(y1, y2))
                },
            })
        })
        .collect()
}
#[cfg(test)]
mod tests;
