//! Connections name both the destination object and its pin.
use std::collections::BTreeSet;

use crate::builder::Builder;
use crate::diagnostics::ImportIssue;
use crate::{ImportError, ImportItem};

use super::super::Findings;
use super::super::wire::{Kind, Pin};
use super::{Graph, Node, NodeIndex, has_text};

#[derive(Clone, Copy)]
pub(super) struct PinSite {
    node: NodeIndex,
    side: Side,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Side {
    Input,
    Output,
}

impl Side {
    fn property(self) -> &'static str {
        match self {
            Self::Input => "InputPins",
            Self::Output => "OutputPins",
        }
    }
}

impl<'a> Node<'a> {
    fn pins(&self) -> impl Iterator<Item = (Side, usize, &'a Pin)> {
        let props = self.props();
        [
            (Side::Input, &props.input_pins),
            (Side::Output, &props.output_pins),
        ]
        .into_iter()
        .flat_map(|(side, pins)| {
            pins.iter()
                .enumerate()
                .map(move |(index, pin)| (side, index, pin))
        })
    }
}

impl<'a> Graph<'a> {
    pub(super) fn index_pins(&mut self, findings: &mut Vec<ImportItem>) -> Result<(), ImportError> {
        for (index, node) in self.nodes.iter().enumerate() {
            for (side, pin_index, pin) in node.pins() {
                let site = PinSite {
                    node: NodeIndex(index),
                    side,
                };
                let pointer = format!("/Properties/{}/{pin_index}", side.property());
                if pin.id.is_empty()
                    || self.by_id.contains_key(pin.id.as_str())
                    || self.pins.insert(&pin.id, site).is_some()
                {
                    findings.invalid(
                        node.package.file,
                        &node.pointer(&format!("{pointer}/Id")),
                        "Empty or repeated articy pin ID.",
                    )?;
                }
                if pin.owner != node.id() {
                    findings.invalid(
                        node.package.file,
                        &node.pointer(&format!("{pointer}/Owner")),
                        "Pin owner does not match its containing object.",
                    )?;
                }
                self.incoming
                    .extend(pin.connections.iter().map(|link| link.target.as_str()));
            }
            if node.kind == Some(Kind::Jump) {
                self.incoming.extend(node.props().target.as_deref());
            }
        }
        for node in &self.nodes {
            for (side, pin_index, pin) in node.pins() {
                let mut destinations = BTreeSet::new();
                for (index, link) in pin.connections.iter().enumerate() {
                    let path = format!(
                        "/Properties/{}/{pin_index}/Connections/{index}",
                        side.property()
                    );
                    if self.destination(&link.target, &link.target_pin).is_none() {
                        findings.invalid(
                            node.package.file,
                            &node.pointer(&path),
                            "Connection does not resolve to the given object and its pin.",
                        )?;
                    } else if !destinations.insert(link.target_pin.as_str()) {
                        findings.invalid(
                            node.package.file,
                            &node.pointer(&path),
                            "Repeated connection to the same target pin.",
                        )?;
                    }
                }
            }
            if node.kind == Some(Kind::Jump) {
                let props = node.props();
                if props
                    .target
                    .as_deref()
                    .zip(props.target_pin.as_deref())
                    .and_then(|(id, pin)| self.destination(id, pin))
                    .is_none()
                {
                    findings.invalid(
                        node.package.file,
                        &node.pointer("/Properties/TargetPin"),
                        "Jump does not resolve to the given object and its pin.",
                    )?;
                }
            }
        }
        Ok(())
    }

    fn destination(&self, id: &str, pin: &str) -> Option<PinSite> {
        let site = *self.pins.get(pin)?;
        (self.by_id.get(id) == Some(&site.node)).then_some(site)
    }

    pub(super) fn pin_scripts(
        node: &Node<'_>,
        builder: &mut Builder<'_>,
    ) -> Result<(bool, bool), ImportError> {
        let (mut entry, mut exit) = (false, false);
        for (side, index, _) in node.pins().filter(|(_, _, pin)| has_text(Some(&pin.text))) {
            let detail = match side {
                Side::Input => {
                    entry = true;
                    "Script on an input pin blocks entry. Replace it with a schema query and a visibility condition."
                }
                Side::Output => {
                    exit = true;
                    "Script on an output pin blocks continuation. Replace it with a schema effect handled by the game."
                }
            };
            builder.issue(
                ImportIssue::Unsupported,
                node.at(&format!("/Properties/{}/{index}/Text", side.property())),
                "pin script",
                detail,
            )?;
        }
        Ok((entry, exit))
    }

    pub(super) fn next(
        &self,
        node: &Node<'_>,
        builder: &mut Builder<'_>,
    ) -> Result<Option<&'a str>, ImportError> {
        let props = node.props();
        let container = node.kind == Some(Kind::Container);
        let (used, unused) = if container {
            (Side::Input, Side::Output)
        } else {
            (Side::Output, Side::Input)
        };
        let mut links = Vec::new();
        let mut unexpected = false;
        for (side, pin_index, pin) in node
            .pins()
            .filter(|(_, _, pin)| !pin.connections.is_empty())
        {
            let path = format!("/Properties/{}/{pin_index}/Connections", side.property());
            if side == unused || node.kind == Some(Kind::Jump) {
                builder.issue(
                    ImportIssue::Unsupported, node.at(&path), "pin layout",
                    "This layout uses connections on a pin outside the supported entry or continuation path.",
                )?;
                unexpected = true;
            } else {
                links.extend(pin.connections.iter().map(|link| (pin_index, link)));
            }
        }
        if links.len() > 1 && node.kind != Some(Kind::Condition) {
            let choice_candidates = !container
                && links.iter().all(|(pin, link)| {
                    *pin == links[0].0
                        && self
                            .by_id
                            .get(link.target.as_str())
                            .is_some_and(|&index| self.nodes[index.0].kind == Some(Kind::Fragment))
                });
            let (construct, detail) = if container {
                (
                    "branch",
                    "Multiple container entry links require manual entry routing. The importer cannot select an entry.",
                )
            } else if choice_candidates {
                (
                    "choice",
                    "Fan-out to dialogue fragments contains choice candidates. Review whether the original presents them and recreate their labels and visibility conditions.",
                )
            } else {
                (
                    "branch",
                    "Fan-out may be automatic branching or player choices. Resolve the flow and visibility manually.",
                )
            };
            builder.issue(
                ImportIssue::Unsupported,
                node.at(&format!("/Properties/{}", used.property())),
                construct,
                detail,
            )?;
        }
        let multiple_pins = if container {
            props.input_pins.len() > 1
        } else {
            props.output_pins.len() > 1
        };
        if multiple_pins && node.kind != Some(Kind::Condition) {
            builder.issue(
                ImportIssue::Unsupported, node.at(&format!("/Properties/{}", used.property())), "branch",
                "Multiple pins require manual entry or automatic routing. The importer cannot select a pin.",
            )?;
        }
        if unexpected || multiple_pins || links.len() > 1 || node.kind == Some(Kind::Condition) {
            return Ok(None);
        }
        let (id, pin, pointer) = if node.kind == Some(Kind::Jump) {
            let Some((id, pin)) = props.target.as_deref().zip(props.target_pin.as_deref()) else {
                return Ok(None);
            };
            (id, pin, "/Properties/TargetPin".to_owned())
        } else if let Some((pin_index, link)) = links.first() {
            (
                link.target.as_str(),
                link.target_pin.as_str(),
                format!("/Properties/{}/{pin_index}/Connections/0", used.property()),
            )
        } else {
            return Ok(None);
        };
        let Some(site) = self.destination(id, pin) else {
            return Ok(None);
        };
        let target = &self.nodes[site.node.0];
        let same_scope = if container {
            target.props().parent.as_deref() == Some(node.id())
        } else {
            target.props().parent == props.parent
        };
        let entry_pins = target.props().input_pins.len();
        if site.side == Side::Input && same_scope && entry_pins == 1 && target.is_flow() {
            Ok(Some(target.id()))
        } else {
            builder.issue(
                ImportIssue::Unsupported, node.at(&pointer), "connection",
                "Continuation requires a single input on a flow node in the same scope, or a child of the container being entered. Container exits and cross-scope routing require manual migration.",
            )?;
            Ok(None)
        }
    }
}
