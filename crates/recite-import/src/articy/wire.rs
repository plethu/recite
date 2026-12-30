use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Objects {
    pub(super) objects: Vec<Object>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Object {
    #[serde(rename = "Type")]
    pub(super) kind: String,
    pub(super) properties: Properties,
    pub(super) template: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Properties {
    pub(super) id: String,
    pub(super) parent: Option<String>,
    pub(super) technical_name: Option<String>,
    pub(super) speaker: Option<String>,
    pub(super) text: Option<String>,
    pub(super) menu_text: Option<String>,
    pub(super) stage_directions: Option<String>,
    pub(super) expression: Option<String>,
    pub(super) target: Option<String>,
    pub(super) target_pin: Option<String>,
    #[serde(default)]
    pub(super) input_pins: Vec<Pin>,
    #[serde(default)]
    pub(super) output_pins: Vec<Pin>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Pin {
    pub(super) id: String,
    pub(super) owner: String,
    pub(super) text: String,
    #[serde(default)]
    pub(super) connections: Vec<Connection>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Connection {
    pub(super) target: String,
    pub(super) target_pin: String,
}

pub(super) type Texts = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Definitions {
    pub(super) object_definitions: Vec<Definition>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Definition {
    #[serde(rename = "Type")]
    pub(super) kind: String,
    pub(super) inherits_from: Option<String>,
    template: Option<Value>,
}

impl Definition {
    fn has_features(&self) -> bool {
        self.template
            .as_ref()
            .and_then(|template| template.get("Features"))
            .is_some_and(|features| !features.as_array().is_some_and(Vec::is_empty))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    Container,
    Fragment,
    Hub,
    Jump,
    Condition,
    Instruction,
    Entity,
    Other,
}

impl Kind {
    pub(super) fn resolve(kind: &str, definitions: &BTreeMap<&str, &Definition>) -> Option<Self> {
        let mut kind = kind;
        let mut visited = BTreeSet::new();
        loop {
            let known = match kind {
                "Dialogue" | "FlowFragment" => Self::Container,
                "DialogueFragment" => Self::Fragment,
                "Hub" => Self::Hub,
                "Jump" => Self::Jump,
                "Condition" => Self::Condition,
                "Instruction" => Self::Instruction,
                "Entity" => Self::Entity,
                "Comment" | "UserFolder" | "Asset" => Self::Other,
                _ => {
                    if !visited.insert(kind) {
                        return None;
                    }
                    let definition = definitions.get(kind)?;
                    if definition.has_features() {
                        return None;
                    }
                    kind = definition.inherits_from.as_deref()?;
                    continue;
                }
            };
            return Some(known);
        }
    }

    pub(super) fn is_flow(self) -> bool {
        !matches!(self, Self::Entity | Self::Other)
    }
}
