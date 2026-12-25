//! Reads everything a schema describes in some dialogue.
use std::borrow::Cow;

use recite_core::schema::MetadataTarget;

use super::File;
use super::statements::{Placeholder, Statement};
use super::values::{Call, Condition, Metadata};

pub(crate) enum Part<'r, 'a> {
    Condition(&'r Call<'a>),
    /// A call with the answers that have a case.
    Match(&'r Call<'a>, Vec<&'r str>),
    Effect(&'r Call<'a>),
    Metadata(MetadataTarget, &'r Metadata<'a>),
    Speaker(&'r str),
    Text(&'r str),
    /// A passage that's left for the author.
    Todo(&'r [String]),
    Placeholder(&'r Placeholder<'a>),
    /// The input that has a plural line's count.
    Count(&'r str),
}

pub(crate) fn visit<'a>(files: &[File<'a>], visitor: &mut impl FnMut(Part<'_, 'a>)) {
    for block in files.iter().flat_map(|file| &file.blocks) {
        speaker(block.speaker.as_ref(), visitor);
        visitor(Part::Metadata(MetadataTarget::Block, &block.metadata));
        statements(&block.statements, visitor);
    }
}

fn speaker<'a>(speaker: Option<&Cow<'a, str>>, visitor: &mut impl FnMut(Part<'_, 'a>)) {
    if let Some(speaker) = speaker {
        visitor(Part::Speaker(speaker));
    }
}

fn statements<'a>(items: &[Statement<'a>], visitor: &mut impl FnMut(Part<'_, 'a>)) {
    for statement in items {
        match statement {
            Statement::Line(line) => {
                speaker(line.speaker.as_ref(), visitor);
                visitor(Part::Text(&line.text));
                if let Some(plural) = &line.plural {
                    visitor(Part::Text(&plural.text));
                    visitor(Part::Count(&plural.input));
                }
                shown(&line.placeholders, visitor);
                visitor(Part::Metadata(MetadataTarget::Line, &line.metadata));
                statements(&line.choices, visitor);
            }
            Statement::Choice(choice) => {
                visitor(Part::Text(&choice.text));
                shown(&choice.placeholders, visitor);
                visitor(Part::Metadata(MetadataTarget::Choice, &choice.metadata));
                if let Some(requires) = &choice.requires {
                    condition(requires, visitor);
                }
            }
            Statement::If {
                condition: asked,
                then,
                otherwise,
            } => {
                condition(asked, visitor);
                statements(then, visitor);
                statements(otherwise, visitor);
            }
            Statement::Match { call, cases } => {
                let answers = cases.iter().filter_map(|case| case.value.as_deref());
                visitor(Part::Match(call, answers.collect()));
                for case in cases {
                    statements(&case.statements, visitor);
                }
            }
            Statement::Effect { call, .. } => visitor(Part::Effect(call)),
            Statement::Todo { passage, .. } => visitor(Part::Todo(passage)),
            Statement::Jump { .. } | Statement::Comment { .. } => {}
        }
    }
}

fn shown<'a>(placeholders: &[Placeholder<'a>], visitor: &mut impl FnMut(Part<'_, 'a>)) {
    for placeholder in placeholders {
        visitor(Part::Placeholder(placeholder));
    }
}

fn condition<'a>(asked: &Condition<'a>, visitor: &mut impl FnMut(Part<'_, 'a>)) {
    match asked {
        Condition::Call(call) => visitor(Part::Condition(call)),
        Condition::Not(inner) => condition(inner, visitor),
        Condition::All(parts) | Condition::Any(parts) => {
            for part in parts {
                condition(part, visitor);
            }
        }
    }
}
