//! Reads or changes everything a schema describes in some dialogue.
use std::borrow::Cow;

use recite_core::schema::MetadataTarget;

use super::File;
use super::statements::{Placeholder, Statement};
use super::values::{Call, Condition, Metadata};

pub(crate) enum Part<'r, 'a> {
    Condition(&'r mut Call<'a>),
    /// A call with the answers that have a case.
    Match(&'r mut Call<'a>, Vec<&'r str>),
    Effect(&'r mut Call<'a>),
    Metadata(MetadataTarget, &'r mut Metadata<'a>),
    Speaker(&'r str),
    Text(&'r str),
    Placeholder(&'r Placeholder<'a>),
    /// The input that has a plural line's count.
    Count(&'r str),
}

pub(crate) fn visit<'a>(files: &mut [File<'a>], visitor: &mut impl FnMut(Part<'_, 'a>)) {
    for block in files.iter_mut().flat_map(|file| &mut file.blocks) {
        speaker(block.speaker.as_ref(), visitor);
        visitor(Part::Metadata(MetadataTarget::Block, &mut block.metadata));
        statements(&mut block.statements, visitor);
    }
}

fn speaker<'a>(speaker: Option<&Cow<'a, str>>, visitor: &mut impl FnMut(Part<'_, 'a>)) {
    if let Some(speaker) = speaker {
        visitor(Part::Speaker(speaker));
    }
}

fn statements<'a>(items: &mut [Statement<'a>], visitor: &mut impl FnMut(Part<'_, 'a>)) {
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
                visitor(Part::Metadata(MetadataTarget::Line, &mut line.metadata));
                statements(&mut line.choices, visitor);
            }
            Statement::Choice(choice) => {
                visitor(Part::Text(&choice.text));
                shown(&choice.placeholders, visitor);
                visitor(Part::Metadata(MetadataTarget::Choice, &mut choice.metadata));
                if let Some(requires) = &mut choice.requires {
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
                    statements(&mut case.statements, visitor);
                }
            }
            Statement::Effect { call, .. } => visitor(Part::Effect(call)),
            Statement::Jump { .. } | Statement::Comment { .. } => {}
        }
    }
}

fn shown<'a>(placeholders: &[Placeholder<'a>], visitor: &mut impl FnMut(Part<'_, 'a>)) {
    for placeholder in placeholders {
        visitor(Part::Placeholder(placeholder));
    }
}

fn condition<'a>(asked: &mut Condition<'a>, visitor: &mut impl FnMut(Part<'_, 'a>)) {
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
