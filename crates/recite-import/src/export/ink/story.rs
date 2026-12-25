//! Blocks as Ink knots.
use std::collections::BTreeSet;

use recite_core::ast::{ChoiceEcho, EffectMode, PLURAL_COUNT_BINDING, SourceMetadata, SourceText};
use recite_core::{SourcePosition, SourceSpan};

use super::flow::{END, Flow};
use super::plurals::{pick, source_rule};
use super::text::{self, Loss, Place, Project as _};
use super::vocabulary::{Call, Returns, Vocabulary, Wording};
use crate::export::languages::Language;
use crate::export::metadata::{scalar_text, scalars};
use crate::export::sink::{
    Block, Branch, CasePosition, Choice, Effect, Jump, Line, Sink, Target, UNREACHABLE,
};
use crate::export::walk::condition_parameters;
use crate::export::{ExportIssue, ExportRequest};

const ID: &str = "id";
const SPEAKER: &str = "speaker";

/// Writes the project's story in one language.
pub(super) struct Story<'s, 'a> {
    request: &'s ExportRequest<'a>,
    /// `None` for the language the project is written in.
    language: Option<&'s Language<'a>>,
    vocabulary: &'s mut Vocabulary<'a>,
    named_speakers: BTreeSet<String>,
    flow: Flow,
}

impl<'s, 'a> Story<'s, 'a> {
    pub(super) fn new(
        request: &'s ExportRequest<'a>,
        language: Option<&'s Language<'a>>,
        vocabulary: &'s mut Vocabulary<'a>,
    ) -> Self {
        Self {
            request,
            language,
            vocabulary,
            named_speakers: BTreeSet::new(),
            flow: Flow::default(),
        }
    }

    pub(super) fn finish_file(&mut self) -> String {
        self.flow.finish_file()
    }

    /// The text of a line or choice in this story's language.
    fn words(&mut self, said: &Said<'_>, place: Place) -> String {
        let source = said
            .texts
            .iter()
            .map(|text| text.text.as_str())
            .collect::<Vec<_>>();
        let translated = self
            .language
            .and_then(|language| language.translations(said.id, &source).next());
        let forms = translated
            .as_ref()
            .map_or(&*source, |translated| translated.forms);
        let mut wording = Wording {
            vocabulary: &mut *self.vocabulary,
            bindings: &said.bindings,
            span: &said.texts[0].span,
        };
        let mut words = Vec::with_capacity(forms.len());
        let mut losses = Vec::with_capacity(forms.len());
        for form in forms {
            let written = text::dialogue(form, place, &mut wording);
            words.push(written.text);
            losses.push(written.losses);
        }
        let text = if source.len() > 1 {
            let count = wording.placeholder(PLURAL_COUNT_BINDING);
            let rule = translated
                .as_ref()
                .and_then(|translated| translated.catalog.rule.clone())
                .unwrap_or_else(source_rule);
            pick(&rule, &count, &words)
        } else {
            words.swap_remove(0)
        };
        for (index, losses) in losses.into_iter().enumerate() {
            for Loss { detail, bytes } in losses {
                let span = match &translated {
                    Some(translated) => translated.span.clone(),
                    None => said.texts[index].span_of(bytes),
                };
                self.vocabulary.report(ExportIssue::Changed, &span, detail);
            }
        }
        text
    }

    /// Metadata as tags, with a space before each.
    fn tags(&mut self, metadata: &SourceMetadata, place: Place) -> Vec<String> {
        let mut tags = Vec::new();
        for entry in metadata.iter() {
            for value in scalars(&entry.value) {
                let is_free = !matches!(&*entry.key, ID | SPEAKER);
                let value = scalar_text(value);
                let tag = text::tag(&entry.key, &value, place);
                let start = || SourceSpan::point("", SourcePosition::START);
                let span = entry.source_span.clone().unwrap_or_else(start);
                match tag.filter(|_| is_free) {
                    Some(tag) => {
                        tags.push(tag);
                        if text::has_extra_spaces(&value) {
                            self.vocabulary
                                .report(ExportIssue::Changed, &span, text::SPACES);
                        }
                    }
                    None => {
                        let detail = format!("`{}` can't be written as an Ink tag.", entry.key);
                        self.vocabulary.report(ExportIssue::LeftOut, &span, detail);
                    }
                }
            }
        }
        tags
    }

    /// The tags of a line or choice, each after a space.
    fn trailing_tags(
        &mut self,
        id: &str,
        speaker: Option<&str>,
        metadata: &SourceMetadata,
        place: Place,
    ) -> String {
        let id = self.request.original_id(id).to_owned();
        [Some((ID, &*id)), speaker.map(|speaker| (SPEAKER, speaker))]
            .into_iter()
            .flatten()
            .filter_map(|(key, value)| text::tag(key, value, place))
            .chain(self.tags(metadata, place))
            .fold(String::new(), |tags, tag| tags + " " + &tag)
    }

    fn report_speaker(&mut self, id: &str, span: &SourceSpan) {
        let name = self
            .request
            .schema
            .and_then(|schema| schema.speakers.get(id))
            .and_then(|speaker| speaker.display_name.as_deref());
        if let Some(name) = name
            && self.named_speakers.insert(id.to_owned())
        {
            let detail = format!("Ink gets this speaker's ID, `{id}`, but not the name `{name}`.");
            self.vocabulary.report(ExportIssue::LeftOut, span, detail);
        }
    }

    fn divert(&mut self, target: Target<'_>) -> String {
        match target {
            Target::Block(block) => format!("-> {}", self.vocabulary.knots.of(block)),
            Target::End => END.to_owned(),
        }
    }
}

/// A line or choice, whose texts are its own and any plural's.
struct Said<'l> {
    id: &'l str,
    texts: Vec<&'l SourceText>,
    bindings: Vec<recite_core::ast::InterpolationBinding>,
}

impl Sink for Story<'_, '_> {
    fn block(&mut self, block: &Block<'_>) {
        let name = self.vocabulary.knots.of(block.id);
        if name != self.request.original_block(block.id) {
            self.vocabulary.changed(block.span, "knot", block.id, &name);
        }
        self.flow.knot(&name);
        for tag in self.tags(block.metadata, Place::Line) {
            self.flow.write(&tag);
        }
    }

    fn line(&mut self, line: &Line<'_>) {
        if let Some(speaker) = line.speaker {
            self.report_speaker(speaker, &line.text.span);
        }
        let said = Said {
            id: line.id,
            texts: std::iter::once(line.text).chain(line.plural).collect(),
            bindings: line.bindings.clone(),
        };
        let words = self.words(&said, Place::Line);
        let tags = self.trailing_tags(line.id, line.speaker, line.metadata, Place::Line);
        self.flow.statement(&format!("{words}{tags}"));
    }

    fn choice(&mut self, choice: &Choice<'_>) {
        let said = Said {
            id: choice.id,
            texts: vec![choice.text],
            bindings: choice.bindings.clone(),
        };
        let condition = match choice.requires {
            Some(requires) => {
                self.vocabulary.report(
                    ExportIssue::Changed,
                    choice.span,
                    "Ink hides this choice when it's unavailable.",
                );
                format!("{{{}}} ", self.vocabulary.condition(requires))
            }
            None => String::new(),
        };
        if choice.reason.is_some() {
            self.vocabulary.report(
                ExportIssue::LeftOut,
                choice.span,
                "Ink can't show why this choice is unavailable.",
            );
        }
        let words = self.words(&said, Place::Choice);
        let tags = self.trailing_tags(choice.id, None, choice.metadata, Place::Choice);
        let mut statement = format!("+ {condition}[{words}{tags}]");
        match choice.echo {
            ChoiceEcho::None => {}
            ChoiceEcho::SelectedText => {
                let echo = self.words(&said, Place::Echo);
                let tags = self.trailing_tags(choice.id, None, choice.metadata, Place::Echo);
                statement.extend([" ", &echo, &tags]);
            }
            ChoiceEcho::Line(line) => {
                let detail = format!(
                    "Ink won't play the line `{}` after this choice.",
                    line.as_str()
                );
                self.vocabulary
                    .report(ExportIssue::LeftOut, choice.span, detail);
            }
        }
        let divert = self.divert(choice.target);
        let condition = choice.requires.map(|_| choice.span);
        self.flow.choice(&statement, &divert, condition);
    }

    fn end_prompt(&mut self) {
        if let Some(first) = self.flow.end_prompt() {
            self.vocabulary.report(
                ExportIssue::Changed,
                &first,
                "If every choice here is hidden, the Ink story ends.",
            );
        }
    }

    fn jump(&mut self, jump: &Jump<'_>) {
        let divert = self.divert(jump.target);
        self.flow.divert(&divert);
    }

    fn effect(&mut self, effect: &Effect<'_>) {
        let detail = match effect.mode {
            EffectMode::Immediate => None,
            EffectMode::Deferred => {
                Some("Ink runs this effect straight away, not at the end of the dialogue.")
            }
            EffectMode::Blocking => Some("Ink doesn't wait for this effect to finish."),
        };
        if let Some(detail) = detail {
            self.vocabulary
                .report(ExportIssue::Changed, effect.span, detail);
        }
        let params = self
            .request
            .schema
            .and_then(|schema| schema.effects.get(effect.function))
            .map(|definition| definition.params.as_slice());
        let call = self.vocabulary.call(&Call {
            function: effect.function,
            args: &effect.args,
            params,
            returns: Returns::Nothing,
            span: effect.span,
        });
        self.flow.statement(&format!("~ {call}"));
    }

    fn branch(&mut self, branch: &Branch<'_>) {
        match branch {
            Branch::If(condition) => {
                let condition = self.vocabulary.condition(condition);
                self.flow.open(&condition);
            }
            Branch::Case {
                position,
                function,
                args,
                value,
                span,
            } => {
                match position {
                    CasePosition::First => {
                        let call = self.vocabulary.call(&Call {
                            function,
                            args,
                            params: condition_parameters(self.request.schema, function),
                            returns: Returns::String,
                            span,
                        });
                        self.flow.open(&call);
                    }
                    CasePosition::Later => self.flow.end_case(),
                }
                self.flow.case(&text::string(value));
            }
            Branch::Otherwise => {
                self.flow.end_case();
                self.flow.case("else");
            }
            Branch::End => {
                self.flow.end_case();
                self.flow.close();
            }
        }
    }

    fn comment(&mut self, text: &str) {
        self.flow.write(format!("// {text}").trim_end());
    }

    fn unreachable(&mut self, span: &SourceSpan) {
        self.vocabulary
            .report(ExportIssue::Changed, span, UNREACHABLE);
    }
}
