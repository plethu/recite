//! Blocks as Twee passages.
use recite_core::ast::{
    Argument, ChoiceEcho, ConditionCall, ConditionExpression, InterpolationBinding, SourceMetadata,
    SourceText,
};
use recite_core::po::PluralRule;
use recite_core::{ScalarValue, SourcePosition, SourceSpan};

use super::names::Vocabulary;
use super::text::{self, Unit};
use crate::export::languages::Language;
use crate::export::metadata::{scalar_text, scalars};
use crate::export::pieces::{Piece, pieces};
use crate::export::sink::{
    Block, Branch, CasePosition, Choice, Effect, Jump, Line, Sink, Target, UNREACHABLE,
};
use crate::export::walk::{condition_parameters, ordered};
use crate::export::{ExportIssue, ExportRequest, expression};

/// The text of a link that stands for a jump. It needs no translation.
const JUMP: &str = "→";

/// Writes the project's passages in one language.
pub(super) struct Passages<'s, 'a> {
    request: &'s ExportRequest<'a>,
    /// `None` for the language the project is written in.
    language: Option<&'s Language<'a>>,
    vocabulary: &'s mut Vocabulary,
    leads_to_end: bool,
    last: Last,
    /// The comments before a file's first block, which go in its passage.
    opening: Vec<String>,
    out: String,
}

/// What a passage's last line is, which decides whether a blank line follows.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Last {
    /// Nothing yet of the file being read.
    File,
    Header,
    Text,
    Link,
    Comment,
}

impl<'s, 'a> Passages<'s, 'a> {
    pub(super) fn new(
        request: &'s ExportRequest<'a>,
        language: Option<&'s Language<'a>>,
        vocabulary: &'s mut Vocabulary,
    ) -> Self {
        Self {
            request,
            language,
            vocabulary,
            leads_to_end: false,
            last: Last::File,
            opening: Vec::new(),
            out: String::new(),
        }
    }

    pub(super) fn start_file(&mut self) {
        self.last = Last::File;
    }

    pub(super) fn finish(mut self) -> String {
        if self.leads_to_end {
            self.out.extend(["\n:: ", &self.vocabulary.end, "\n"]);
        }
        self.out
    }

    fn write(&mut self, line: &str, kind: Last) {
        let is_apart = match (self.last, kind) {
            (Last::File | Last::Header | Last::Comment, _)
            | (Last::Link, Last::Link | Last::Comment) => false,
            (Last::Text, _) | (Last::Link, _) => true,
        };
        if is_apart {
            self.out.push('\n');
        }
        self.out.push_str(line);
        self.out.push('\n');
        self.last = kind;
    }

    fn note(&mut self, text: &str) {
        self.write(&text::comment(text), Last::Comment);
    }

    fn link(&mut self, text: &str, target: Target<'_>) {
        let target = match target {
            Target::Block(block) => self.vocabulary.passages.of(block),
            Target::End => {
                self.leads_to_end = true;
                self.vocabulary.end.clone()
            }
        };
        self.write(&format!("[[{text}->{target}]]"), Last::Link);
    }

    /// The text in this story's language, with where it is. A plural has the text for the
    /// most counts.
    fn units(
        &mut self,
        id: &str,
        texts: &[&SourceText],
        bindings: &[InterpolationBinding],
    ) -> (Vec<Unit>, SourceSpan) {
        if self.language.is_none() {
            for binding in bindings
                .iter()
                .filter(|binding| binding.name != binding.value)
            {
                // A plural count can select a form without appearing in either text.
                if !texts.iter().any(|text| {
                    pieces(&text.text, |name| self.vocabulary.declared_tags.contains(name))
                        .any(|(_, piece)| matches!(piece, Piece::Placeholder(name) if name == binding.name))
                }) {
                    continue;
                }
                self.leave_out(
                    &texts[0].span,
                    format!(
                        "Twee can't keep the binding of `{{{}}}` to `${}`.",
                        binding.name, binding.value
                    ),
                );
            }
        }
        let source = texts
            .iter()
            .map(|text| text.text.as_str())
            .collect::<Vec<_>>();
        let own = texts[texts.len() - 1];
        let translated = self.language.and_then(|language| {
            let translated = language.translations(id, &source).next()?;
            let rule = translated.catalog.rule.as_ref();
            let form = rule.and_then(most_used_form);
            let text = form
                .and_then(|form| translated.forms.get(form))
                .or(translated.forms.last())?;
            Some((*text, translated.span))
        });
        let (text, span) = translated.unwrap_or_else(|| (&*own.text, own.span.clone()));
        let mut units = Vec::new();
        let tags = self.vocabulary.declared_tags.clone();
        for (bytes, piece) in pieces(text, |name| tags.contains(name)) {
            match piece {
                Piece::Character(character) => units.push(Unit::Character(character)),
                Piece::Placeholder(name) => {
                    let variable = self.vocabulary.variable(name, &span);
                    units.push(Unit::Variable(variable));
                }
                Piece::Tag(tag) => {
                    self.vocabulary.show_tag(tag.name, &span);
                    units.extend(text[bytes].chars().map(Unit::Character));
                }
            }
        }
        (units, span)
    }

    fn speaker(&self, id: &str) -> String {
        let name = self
            .request
            .schema
            .and_then(|schema| schema.speakers.get(id))
            .and_then(|speaker| speaker.display_name.as_deref());
        let shown = match (name, self.language) {
            (Some(name), Some(language)) => language.speaker_name(id, name),
            (Some(name), None) => name,
            (None, _) => id,
        };
        format!("{shown}: ")
    }

    fn leave_out(&mut self, span: &SourceSpan, detail: impl Into<String>) {
        self.vocabulary.report(ExportIssue::LeftOut, span, detail);
    }

    fn leave_out_metadata(&mut self, metadata: &SourceMetadata) {
        for entry in metadata.iter() {
            let start = || SourceSpan::point("", SourcePosition::START);
            let span = entry.source_span.clone().unwrap_or_else(start);
            self.leave_out(
                &span,
                format!("Twee has no place for `{}` here.", entry.key),
            );
        }
    }

    fn condition(&self, condition: &ConditionExpression) -> String {
        expression::condition(condition, &mut |call: &ConditionCall| {
            let params = condition_parameters(self.request.schema, &call.function);
            written_call(&call.function, &ordered(&call.args, params))
        })
    }

    /// Reports a condition where its first call is.
    fn leave_out_condition(&mut self, condition: &ConditionExpression, detail: &str) {
        let mut first = None;
        condition.visit_calls(&mut |call| {
            first.get_or_insert(&call.span);
        });
        if let Some(span) = first {
            self.leave_out(span, detail);
        }
    }
}

/// The form that the most counts take.
fn most_used_form(rule: &PluralRule) -> Option<usize> {
    let mut uses = vec![0; rule.forms()];
    for count in 0..200 {
        *uses.get_mut(rule.form(count).ok()?)? += 1;
    }
    (0..uses.len()).max_by_key(|&form| uses[form])
}

/// A call as Recite has it, for a comment.
fn written_call(function: &str, args: &[&Argument]) -> String {
    let args = args
        .iter()
        .map(|argument| match argument {
            Argument::Identifier(text) => text.clone(),
            Argument::Value(ScalarValue::String(text)) => format!("{text:?}"),
            Argument::Value(ScalarValue::Integer(number)) => number.to_string(),
            Argument::Value(ScalarValue::Float(number)) => number.to_string(),
            Argument::Value(ScalarValue::Boolean(value)) => value.to_string(),
        })
        .collect::<Vec<_>>();
    format!("{function}({})", args.join(", "))
}

const ALWAYS_SHOWN: &str = "Twee can't check conditions, so this always shows.";

impl Sink for Passages<'_, '_> {
    fn block(&mut self, block: &Block<'_>) {
        let name = self.vocabulary.passages.of(block.id);
        if name != self.request.original_block(block.id) {
            let detail = format!(
                "Twee can't use the name `{}` for this passage, so it's `{name}`.",
                block.id
            );
            self.vocabulary
                .report(ExportIssue::Changed, block.span, detail);
        }
        let mut tags = Vec::new();
        for entry in block.metadata.iter() {
            for value in scalars(&entry.value) {
                let tag = format!("{}:{}", entry.key, scalar_text(value));
                if tag.contains(char::is_whitespace) {
                    let span = entry.source_span.as_ref().unwrap_or(block.span);
                    self.leave_out(span, format!("Twee has no place for `{}` here.", entry.key));
                } else {
                    tags.push(escaped_tag(&tag));
                }
            }
        }
        let tags = match tags.is_empty() {
            true => String::new(),
            false => format!(" [{}]", tags.join(" ")),
        };
        self.out.extend(["\n:: ", &name, &tags, "\n"]);
        self.last = Last::Header;
        for comment in std::mem::take(&mut self.opening) {
            self.note(&comment);
        }
    }

    fn line(&mut self, line: &Line<'_>) {
        let texts = std::iter::once(line.text)
            .chain(line.plural)
            .collect::<Vec<_>>();
        let (units, span) = self.units(line.id, &texts, &line.bindings);
        if line.plural.is_some() {
            let detail = "Twee can't count, so this always uses the plural text.";
            self.vocabulary.report(ExportIssue::Changed, &span, detail);
        }
        self.leave_out_metadata(line.metadata);
        let speaker = line.speaker.map(|id| self.speaker(id)).unwrap_or_default();
        let units = speaker
            .chars()
            .map(Unit::Character)
            .chain(units)
            .collect::<Vec<_>>();
        self.write(&text::passage(&units), Last::Text);
    }

    fn choice(&mut self, choice: &Choice<'_>) {
        if let Some(requires) = choice.requires {
            let condition = self.condition(requires);
            self.note(&format!("needs {condition}"));
            self.leave_out(choice.span, ALWAYS_SHOWN);
        }
        if *choice.echo != ChoiceEcho::None {
            self.leave_out(choice.span, "Twee can't repeat what the player picks.");
        }
        self.leave_out_metadata(choice.metadata);
        let (units, span) = self.units(choice.id, &[choice.text], &choice.bindings);
        if units.len() > 1 && units.iter().any(|unit| matches!(unit, Unit::Variable(_))) {
            let detail = "SugarCube doesn't fill in variables inside this link's text.";
            self.vocabulary.report(ExportIssue::Changed, &span, detail);
        }
        let (text, is_changed) = text::link(&units);
        if is_changed {
            let detail = format!("Twee links can't hold this text, so it's `{text}`.");
            self.vocabulary.report(ExportIssue::Changed, &span, detail);
        }
        self.link(&text, choice.target);
    }

    fn end_prompt(&mut self) {}

    fn jump(&mut self, jump: &Jump<'_>) {
        match jump.target {
            Target::End if jump.closes_block => {}
            Target::End => {
                self.note("end");
                self.leave_out(
                    jump.span,
                    "Twee can't end partway through a passage, so what follows still shows.",
                );
            }
            Target::Block(_) => {
                self.vocabulary.report(
                    ExportIssue::Changed,
                    jump.span,
                    "Twee can't jump by itself, so this is a link.",
                );
                self.link(JUMP, jump.target);
            }
        }
    }

    fn effect(&mut self, effect: &Effect<'_>) {
        self.note(&written_call(effect.function, &effect.args));
        self.leave_out(effect.span, "Twee has no effects. This is a comment.");
    }

    fn branch(&mut self, branch: &Branch<'_>) {
        match branch {
            Branch::If(condition) => {
                let written = self.condition(condition);
                self.note(&format!("if {written}"));
                self.leave_out_condition(condition, ALWAYS_SHOWN);
            }
            Branch::Case {
                position,
                function,
                args,
                value,
                span,
            } => {
                let start = match position {
                    CasePosition::First => {
                        self.leave_out(span, ALWAYS_SHOWN);
                        "if"
                    }
                    CasePosition::Later => "else if",
                };
                let call = written_call(function, args);
                self.note(&format!("{start} {call} is {value}"));
            }
            Branch::Otherwise => self.note("else"),
            Branch::End => self.note("end if"),
        }
    }

    fn comment(&mut self, text: &str) {
        match self.last {
            _ if text.is_empty() => {}
            Last::File => self.opening.push(text.to_owned()),
            _ => self.note(text),
        }
    }

    fn unreachable(&mut self, span: &SourceSpan) {
        self.vocabulary
            .report(ExportIssue::Changed, span, UNREACHABLE);
    }
}

fn escaped_tag(tag: &str) -> String {
    tag.chars().fold(String::new(), |mut tag, character| {
        if matches!(character, '[' | ']' | '{' | '}' | '\\') {
            tag.push('\\');
        }
        tag.push(character);
        tag
    })
}
