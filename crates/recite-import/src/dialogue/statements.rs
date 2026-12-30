//! What a block says and does.
use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::Origin;
use super::values::{Call, Condition, Metadata};
use crate::Provenance;

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Statement<'a> {
    Line(LineRecord<'a>),
    Choice(ChoiceRecord<'a>),
    Jump {
        target: Target<'a>,
    },
    If {
        condition: Condition<'a>,
        then: Vec<Statement<'a>>,
        #[serde(rename = "else", default, skip_serializing_if = "Vec::is_empty")]
        otherwise: Vec<Statement<'a>>,
    },
    Match {
        #[serde(flatten)]
        call: Call<'a>,
        cases: Vec<Case<'a>>,
    },
    Effect {
        mode: Cow<'a, str>,
        #[serde(flatten)]
        call: Call<'a>,
    },
    Comment {
        text: Cow<'a, str>,
    },
    /// Something of the other tool's that the author has to convert.
    #[serde(skip)]
    Todo {
        passage: Vec<String>,
        provenance: Provenance,
    },
}

pub(super) fn visit_ids<'a>(statements: &'a [Statement<'_>], visitor: &mut impl FnMut(&'a str)) {
    for statement in statements {
        match statement {
            Statement::Line(line) => {
                visitor(&line.id);
                visit_ids(&line.choices, visitor);
            }
            Statement::Choice(choice) => visitor(&choice.id),
            Statement::If {
                then, otherwise, ..
            } => {
                visit_ids(then, visitor);
                visit_ids(otherwise, visitor);
            }
            Statement::Match { cases, .. } => {
                for case in cases {
                    visit_ids(&case.statements, visitor);
                }
            }
            Statement::Jump { .. }
            | Statement::Effect { .. }
            | Statement::Comment { .. }
            | Statement::Todo { .. } => {}
        }
    }
}

#[derive(Deserialize, Serialize)]
pub(crate) struct LineRecord<'a> {
    pub(crate) id: Cow<'a, str>,
    /// The line's own speaker, or its block's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) speaker: Option<Cow<'a, str>>,
    pub(crate) text: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) plural: Option<Plural<'a>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) placeholders: Vec<Placeholder<'a>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) metadata: Metadata<'a>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) choices: Vec<Statement<'a>>,
    #[serde(skip)]
    pub(crate) origin: Origin,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Plural<'a> {
    pub(crate) text: Cow<'a, str>,
    /// The input that has the count.
    pub(crate) input: Cow<'a, str>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Placeholder<'a> {
    pub(crate) name: Cow<'a, str>,
    pub(crate) input: Cow<'a, str>,
    /// Unknown without a schema.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub(crate) value_type: Option<Cow<'a, str>>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct ChoiceRecord<'a> {
    pub(crate) id: Cow<'a, str>,
    pub(crate) text: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) placeholders: Vec<Placeholder<'a>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) metadata: Metadata<'a>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) requires: Option<Condition<'a>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<Cow<'a, str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) echo: Option<Echo<'a>>,
    pub(crate) target: Target<'a>,
    #[serde(skip)]
    pub(crate) origin: Origin,
}

/// A block's ID, or `None` to end the conversation.
pub(crate) type Target<'a> = Option<Cow<'a, str>>;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Echo<'a> {
    SelectedText,
    Line(Cow<'a, str>),
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Case<'a> {
    /// `null` for `:case _`.
    pub(crate) value: Option<Cow<'a, str>>,
    pub(crate) statements: Vec<Statement<'a>>,
}
