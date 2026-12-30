use godot::prelude::*;
use recite_runtime::{ChoiceAvailabilityReason, ChoiceAvailabilityReasonTree};

use crate::adapter_model::reason_tree_kind;
use crate::convert::{origin_dictionary, reason_args_array};

use super::choice::ChoiceSource;

#[derive(Clone, Copy)]
struct ChildIndex(usize);

// The immutable prompt keeps the path valid after the result or parent view is dropped.
#[derive(Clone)]
struct TreeLocation {
    choice: ChoiceSource,
    path: Vec<ChildIndex>,
}

impl TreeLocation {
    fn node(&self) -> Option<&ChoiceAvailabilityReasonTree> {
        let mut node = self.choice.availability()?.reason_tree()?;
        for index in &self.path {
            node = children(node).get(index.0)?;
        }
        Some(node)
    }
}

fn children(tree: &ChoiceAvailabilityReasonTree) -> &[ChoiceAvailabilityReasonTree] {
    match tree {
        ChoiceAvailabilityReasonTree::All(children)
        | ChoiceAvailabilityReasonTree::Any(children) => children,
        _ => &[],
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub(crate) struct ReciteChoiceAvailabilityReasonTree {
    location: TreeLocation,
}

impl ReciteChoiceAvailabilityReasonTree {
    pub(super) fn root(choice: &ChoiceSource) -> Gd<Self> {
        Gd::from_object(Self {
            location: TreeLocation {
                choice: choice.clone(),
                path: Vec::new(),
            },
        })
    }

    fn requirement_text(&self) -> Option<&str> {
        match self.location.node()? {
            ChoiceAvailabilityReasonTree::RequirementSourceText(text) => Some(text),
            _ => None,
        }
    }
}

#[godot_api]
impl ReciteChoiceAvailabilityReasonTree {
    #[func]
    fn kind(&self) -> GString {
        self.location
            .node()
            .map_or_else(GString::new, |tree| reason_tree_kind(tree).into())
    }

    #[func]
    fn children(&self) -> Array<Gd<Self>> {
        let Some(node) = self.location.node() else {
            return Array::new();
        };
        children(node)
            .iter()
            .enumerate()
            .map(|(index, _)| {
                let mut location = self.location.clone();
                location.path.push(ChildIndex(index));
                Gd::from_object(Self { location })
            })
            .collect()
    }

    #[func]
    fn reason(&self) -> Option<Gd<ReciteChoiceAvailabilityReason>> {
        matches!(
            self.location.node(),
            Some(ChoiceAvailabilityReasonTree::Reason(_))
        )
        .then(|| {
            Gd::from_object(ReciteChoiceAvailabilityReason {
                source: ReasonSource::Tree(self.location.clone()),
            })
        })
    }

    #[func]
    fn has_source_text(&self) -> bool {
        self.requirement_text().is_some()
    }

    #[func]
    fn source_text(&self) -> GString {
        self.requirement_text().unwrap_or_default().into()
    }
}

enum ReasonSource {
    Primary(ChoiceSource),
    Tree(TreeLocation),
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub(crate) struct ReciteChoiceAvailabilityReason {
    source: ReasonSource,
}

impl ReciteChoiceAvailabilityReason {
    pub(super) fn primary(choice: &ChoiceSource) -> Gd<Self> {
        Gd::from_object(Self {
            source: ReasonSource::Primary(choice.clone()),
        })
    }

    fn reason(&self) -> Option<&ChoiceAvailabilityReason> {
        match &self.source {
            ReasonSource::Primary(choice) => choice.availability()?.primary_reason(),
            ReasonSource::Tree(location) => match location.node()? {
                ChoiceAvailabilityReasonTree::Reason(reason) => Some(reason),
                _ => None,
            },
        }
    }
}

#[godot_api]
impl ReciteChoiceAvailabilityReason {
    #[func]
    fn id(&self) -> GString {
        self.reason()
            .map_or_else(GString::new, |reason| reason.id.as_str().into())
    }

    #[func]
    fn source_text(&self) -> GString {
        self.reason()
            .map_or_else(GString::new, |reason| reason.source_text.as_str().into())
    }

    #[func]
    fn text(&self) -> GString {
        self.reason()
            .map_or_else(GString::new, |reason| reason.text.as_str().into())
    }

    #[func]
    fn args(&self) -> VarArray {
        self.reason().map_or_else(VarArray::new, reason_args_array)
    }

    #[func]
    fn origin(&self) -> Variant {
        self.reason()
            .and_then(|reason| reason.origin.as_ref())
            .map_or_else(Variant::nil, |origin| {
                origin_dictionary(origin).to_variant()
            })
    }
}
