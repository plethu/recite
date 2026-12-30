mod edges;
mod speech;

use std::collections::{BTreeMap, BTreeSet};

use crate::builder::{Builder, Target};
use crate::diagnostics::ImportIssue;
use crate::names::source_name;
use crate::{ImportError, ImportItem, Provenance};

use super::localisation::Translation;
use super::wire::{Definition, Kind, Object, Properties, Texts};
use super::{Findings, at};
use edges::PinSite;

pub(super) struct Package<'a> {
    pub(super) file: &'a str,
    pub(super) objects: Vec<Object>,
    pub(super) texts_file: Option<&'a str>,
    pub(super) texts: Texts,
}

pub(super) struct Node<'a> {
    package: &'a Package<'a>,
    index: usize,
    object: &'a Object,
    kind: Option<Kind>,
}

impl<'a> Node<'a> {
    fn props(&self) -> &'a Properties {
        &self.object.properties
    }

    pub(super) fn id(&self) -> &'a str {
        &self.props().id
    }

    pub(super) fn at(&self, suffix: &str) -> Provenance {
        at(self.package.file, &self.pointer(suffix), self.id())
    }

    fn pointer(&self, suffix: &str) -> String {
        format!("/Objects/{}{suffix}", self.index)
    }

    pub(super) fn is_flow(&self) -> bool {
        self.kind.is_none_or(Kind::is_flow)
    }
}

/// Position across all packages. Each node also has a package-local index for diagnostics.
#[derive(Clone, Copy, Eq, PartialEq)]
struct NodeIndex(usize);

pub(super) struct Graph<'a> {
    pub(super) nodes: Vec<Node<'a>>,
    by_id: BTreeMap<&'a str, NodeIndex>,
    pins: BTreeMap<&'a str, PinSite>,
    incoming: BTreeSet<&'a str>,
    speakers: BTreeMap<&'a str, String>,
}

impl<'a> Graph<'a> {
    pub(super) fn index(
        packages: &'a [Package<'a>],
        definitions: &BTreeMap<&str, &Definition>,
        findings: &mut Vec<ImportItem>,
    ) -> Result<Self, ImportError> {
        let mut graph = Self {
            nodes: Vec::new(),
            by_id: BTreeMap::new(),
            pins: BTreeMap::new(),
            incoming: BTreeSet::new(),
            speakers: BTreeMap::new(),
        };
        for package in packages {
            for (index, object) in package.objects.iter().enumerate() {
                let kind = Kind::resolve(&object.kind, definitions);
                let node = Node {
                    package,
                    index,
                    object,
                    kind,
                };
                if !crate::originals::restorable(node.id())
                    || graph
                        .by_id
                        .insert(node.id(), NodeIndex(graph.nodes.len()))
                        .is_some()
                {
                    findings.invalid(
                        package.file,
                        &node.pointer("/Properties/Id"),
                        "Invalid or repeated articy object ID. Use a nonempty ID without control characters or surrounding whitespace.",
                    )?;
                }
                graph.nodes.push(node);
            }
        }
        graph.index_pins(findings)?;
        let mut technical_names = BTreeSet::new();
        for node in graph
            .nodes
            .iter()
            .filter(|node| node.kind == Some(Kind::Entity))
        {
            let name = source_name(
                node.props()
                    .technical_name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(node.id()),
            );
            if !technical_names.insert(name.clone()) {
                findings.invalid(
                    node.package.file,
                    &node.pointer("/Properties/TechnicalName"),
                    "Articy entities resolve to the same Recite speaker ID.",
                )?;
            }
            graph.speakers.insert(node.id(), name);
        }
        Ok(graph)
    }

    pub(super) fn start(
        &self,
        manifest: &str,
        findings: &mut Vec<ImportItem>,
    ) -> Result<Option<&Node<'a>>, ImportError> {
        let mut roots = self.nodes.iter().filter(|node| {
            node.kind == Some(Kind::Container)
                && !self.incoming.contains(node.id())
                && node
                    .props()
                    .input_pins
                    .iter()
                    .any(|pin| !pin.connections.is_empty())
        });
        let start = roots.next();
        if roots.next().is_some() || start.is_none() {
            findings.invalid(manifest, "/Packages", "Expected one unlinked Dialogue or FlowFragment with a connected entry pin. The project entry cannot be inferred.")?;
            return Ok(None);
        }
        Ok(start)
    }

    pub(super) fn write(
        &'a self,
        node: &'a Node<'a>,
        languages: &[&str],
        builder: &mut Builder<'_>,
        translations: &mut Vec<Translation<'a>>,
    ) -> Result<(), ImportError> {
        let next = self.next(node, builder)?;
        let (entry_script, exit_script) = Self::pin_scripts(node, builder)?;
        let blocked = Self::unsupported_node(node, builder)?;
        if entry_script || blocked {
            return Ok(());
        }
        if node.kind == Some(Kind::Fragment) {
            self.line(node, languages, builder, translations)?;
        }
        if !exit_script && let Some(target) = next {
            builder.jump(Target::Block(target), node.at("/Properties"))?;
        }
        Ok(())
    }

    fn unsupported_node(node: &Node<'_>, builder: &mut Builder<'_>) -> Result<bool, ImportError> {
        let template_has_values = node.object.template.as_ref().is_some_and(|value| {
            !value.is_null() && !value.as_object().is_some_and(serde_json::Map::is_empty)
        });
        let problem = match node.kind {
            Some(Kind::Condition) => Some((
                "/Properties/Expression",
                "condition",
                "Scripted condition blocks this path. Model it as a schema query and use a Recite conditional or choice requirement.",
            )),
            Some(Kind::Instruction) => Some((
                "/Properties/Expression",
                "instruction",
                "Scripted instruction blocks this path. Model it as a schema effect handled by the game.",
            )),
            None => Some((
                "/Type",
                "template",
                "Unsupported object type, template features, or unresolved inheritance. Restore this node's behavior manually.",
            )),
            _ if has_text(node.props().expression.as_deref()) => Some((
                "/Properties/Expression",
                "script",
                "Node script blocks this path. Replace it with a schema query or effect.",
            )),
            _ if template_has_values => Some((
                "/Template",
                "template",
                "Populated template features block this path. Review their semantics and implement them in Recite.",
            )),
            _ => None,
        };
        if let Some((pointer, construct, detail)) = problem {
            builder.issue(
                ImportIssue::Unsupported,
                node.at(pointer),
                construct,
                detail,
            )?;
        }
        Ok(problem.is_some())
    }
}

fn has_text(text: Option<&str>) -> bool {
    text.is_some_and(|text| !text.trim().is_empty())
}
