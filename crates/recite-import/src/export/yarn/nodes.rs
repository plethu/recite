//! Blocks as Yarn Spinner nodes.
use recite_core::ast::{
    ChoiceEcho, EffectMode, InterpolationBinding, PLURAL_COUNT_BINDING, SourceFile, SourceMetadata,
    SourceMetadataEntry, SourceText,
};
use recite_core::{Indent, SourceSpan};

use super::definitions::{Call, YarnType};
use super::plurals::Categories;
use super::text::{Loss, Place};
use super::translations::{Said, Speaker, Translations};
use super::vocabulary::{Vocabulary, Wording};
use super::{expression, metadata, table_text, text};
use crate::export::metadata::scalars;
use crate::export::sink::{
    Block, Branch, CasePosition, Choice, Effect, Jump, Line, Sink, Target, UNREACHABLE,
};
use crate::export::supplied::CallKind;
use crate::export::walk::condition_parameters;
use crate::export::{ExportIssue, ExportRequest};

pub(super) struct Yarn<'a> {
    request: &'a ExportRequest<'a>,
    pub(super) vocabulary: Vocabulary<'a>,
    pub(super) translations: Translations<'a>,
    /// How a source line's plural reads in the source language.
    plurals: Categories,
    indent: Indent,
    depth: usize,
    node_open: bool,
    /// Whether the open node has nothing but comments.
    node_is_empty: bool,
    /// The open node's title.
    node: String,
    /// How many lines `out` has.
    lines: usize,
    out: String,
}

impl<'a> Yarn<'a> {
    pub(super) fn new(request: &'a ExportRequest<'a>, sources: &[SourceFile]) -> Self {
        let mut vocabulary = Vocabulary::new(request, sources);
        Self {
            request,
            translations: Translations::new(request, &mut vocabulary.findings),
            plurals: Categories::of_source(request.language),
            vocabulary,
            indent: Indent::default(),
            depth: 0,
            node_open: false,
            node_is_empty: false,
            node: String::new(),
            lines: 0,
            out: String::new(),
        }
    }

    pub(super) fn finish_file(&mut self, path: &str) -> String {
        self.close_node();
        self.translations.finish_file(path);
        self.lines = 0;
        std::mem::take(&mut self.out)
    }

    fn close_node(&mut self) {
        if std::mem::take(&mut self.node_open) {
            // Yarn Spinner doesn't load an empty node, and a jump to one is an error.
            if self.node_is_empty {
                self.write("<<stop>>");
            }
            self.end_line("===");
        }
    }

    fn write(&mut self, statement: &str) {
        self.node_is_empty &= statement.starts_with("//");
        self.out.push_str(&self.indent.levels(self.depth));
        self.end_line(statement);
    }

    fn end_line(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push('\n');
        self.lines += 1;
    }

    fn translate(&mut self, said: &Said<'_>, bindings: &[InterpolationBinding], span: &SourceSpan) {
        let expressions = table_text::expressions(said.written).len();
        if let Some(detail) = table_text::mistaken_number(said.written, expressions) {
            self.vocabulary.report(ExportIssue::Changed, span, detail);
        }
        let mut findings = Vec::new();
        let mut wording = Wording {
            vocabulary: &mut self.vocabulary,
            bindings,
            span,
        };
        self.translations
            .add(said, span, &mut wording, &mut findings);
        self.vocabulary.findings.append(&mut findings);
    }

    fn report_text(&mut self, text: &SourceText, losses: Vec<Loss>) {
        for loss in losses {
            let span = text.span_of(loss.bytes);
            self.vocabulary
                .report(ExportIssue::Changed, &span, loss.kind.detail());
        }
    }

    /// Metadata as hashtags after a line's text, with a space before each.
    fn hashtags(&mut self, metadata: &SourceMetadata) -> String {
        let mut hashtags = String::new();
        for entry in metadata.iter() {
            for value in scalars(&entry.value) {
                match metadata::hashtag(&entry.key, value) {
                    Some(hashtag) => hashtags.extend([" #", &hashtag]),
                    None => self.left_out(entry, "hashtag"),
                }
            }
        }
        hashtags
    }

    fn left_out(&mut self, entry: &SourceMetadataEntry, place: &str) {
        let start = SourceSpan::point("", recite_core::SourcePosition::START);
        let span = entry.source_span.clone().unwrap_or(start);
        self.vocabulary.report(
            ExportIssue::LeftOut,
            &span,
            format!(
                "`{}` can't be written as a Yarn Spinner {place}.",
                entry.key
            ),
        )
    }

    fn jump_command(&mut self, target: Target<'_>) -> String {
        match target {
            Target::Block(block) => format!("<<jump {}>>", self.vocabulary.nodes.of(block)),
            Target::End => "<<stop>>".to_owned(),
        }
    }
}

impl Sink for Yarn<'_> {
    fn block(&mut self, block: &Block<'_>) {
        self.close_node();
        if !self.out.is_empty() {
            self.end_line("");
        }
        let title = self.vocabulary.nodes.of(block.id);
        let expected = self.request.original_block(block.id);
        if title != expected {
            self.vocabulary
                .changed(block.span, "node", block.id, &title);
        }
        self.write(&format!("title: {title}"));
        self.node = title;
        for entry in block.metadata.iter() {
            match metadata::header(entry) {
                Some(header) => self.write(&header),
                None => self.left_out(entry, "node header"),
            }
        }
        self.write("---");
        self.node_open = true;
        self.node_is_empty = true;
    }

    fn line(&mut self, line: &Line<'_>) {
        let speaker = line.speaker.map(|id| Speaker {
            id,
            display_name: self
                .request
                .schema
                .and_then(|schema| schema.speakers.get(id))
                .and_then(|speaker| speaker.display_name.as_deref()),
        });
        let place = match speaker {
            Some(_) => Place::Spoken,
            None => Place::Unspoken,
        };
        let mut wording = Wording {
            vocabulary: &mut self.vocabulary,
            bindings: &line.bindings,
            span: &line.text.span,
        };
        let count = line.plural.map(|_| wording.binding(PLURAL_COUNT_BINDING));
        let texts = std::iter::once(line.text)
            .chain(line.plural)
            .collect::<Vec<_>>();
        let source = texts
            .iter()
            .map(|text| text.text.as_str())
            .collect::<Vec<_>>();
        let (said, losses) = match &count {
            Some(count) => {
                let written = text::plural(count, &source, &self.plurals, place, &mut wording);
                (written.text, written.losses)
            }
            None => {
                let written = text::line(&line.text.text, place, &mut wording);
                (written.text, vec![written.losses])
            }
        };
        for (text, losses) in texts.iter().zip(losses) {
            self.report_text(text, losses);
        }
        if line.plural.is_some()
            && let Some(doubt) = self.plurals.doubt.take()
        {
            self.vocabulary.report(
                ExportIssue::Changed,
                &line.text.span,
                doubt.detail(self.request.language),
            );
        }
        let hashtags = self.hashtags(line.metadata);
        let id = self.request.original_id(line.id);
        let prefix = speaker.map_or_else(String::new, Speaker::prefix);
        let written = format!("{prefix}{said}");
        self.translate(
            &Said {
                id: line.id,
                yarn_id: id,
                node: &self.node.clone(),
                line_number: self.lines + 1,
                speaker,
                place,
                source: &source,
                count: count.as_deref(),
                written: &written,
            },
            &line.bindings,
            &line.text.span,
        );
        self.write(&format!("{written} #line:{id}{hashtags}"));
    }

    fn choice(&mut self, choice: &Choice<'_>) {
        let mut wording = Wording {
            vocabulary: &mut self.vocabulary,
            bindings: &choice.bindings,
            span: &choice.text.span,
        };
        let written = text::line(&choice.text.text, Place::Unspoken, &mut wording);
        self.report_text(choice.text, written.losses);
        let condition = choice
            .requires
            .map(|requires| format!(" <<if {}>>", self.vocabulary.condition(requires)));
        if choice.reason.is_some() {
            self.vocabulary.report(
                ExportIssue::LeftOut,
                choice.span,
                "Yarn Spinner has no place for the reason a choice is unavailable.",
            );
        }
        match choice.echo {
            ChoiceEcho::None => {}
            ChoiceEcho::SelectedText | ChoiceEcho::Line(_) => self.vocabulary.report(
                ExportIssue::LeftOut,
                choice.span,
                "In Yarn Spinner, the game decides whether to repeat the chosen option.",
            ),
        }
        let hashtags = self.hashtags(choice.metadata);
        let id = self.request.original_id(choice.id);
        self.translate(
            &Said {
                id: choice.id,
                yarn_id: id,
                node: &self.node.clone(),
                line_number: self.lines + 1,
                speaker: None,
                place: Place::Unspoken,
                source: &[&choice.text.text],
                count: None,
                written: &written.text,
            },
            &choice.bindings,
            &choice.text.span,
        );
        self.write(&format!(
            "-> {}{} #line:{id}{hashtags}",
            written.text,
            condition.unwrap_or_default()
        ));
        self.depth += 1;
        let jump = self.jump_command(choice.target);
        self.write(&jump);
        self.depth -= 1;
    }

    fn jump(&mut self, jump: &Jump<'_>) {
        // A node that runs out ends the dialogue.
        if matches!(jump.target, Target::End) && jump.closes_block {
            return;
        }
        let command = self.jump_command(jump.target);
        self.write(&command);
    }

    fn effect(&mut self, effect: &Effect<'_>) {
        if effect.mode == EffectMode::Deferred {
            self.vocabulary.report(
                ExportIssue::Changed,
                effect.span,
                "This command no longer waits for the end of the dialogue. Yarn Spinner runs \
                 commands as it reaches them.",
            );
        }
        let params = self
            .request
            .schema
            .and_then(|schema| schema.effects.get(effect.function))
            .map(|definition| definition.params.as_slice());
        if let Some(name) = self.vocabulary.commands.new_change(effect.function) {
            self.vocabulary
                .changed(effect.span, "command", effect.function, &name);
        }
        let name = self.vocabulary.commands.of(effect.function);
        let args = &effect.args;
        self.vocabulary
            .supplied
            .call(CallKind::Effect, effect.function, &name);
        self.vocabulary
            .definitions
            .command(&name, &Call { args, params });
        for detail in args.iter().filter_map(|arg| expression::command_loss(arg)) {
            self.vocabulary
                .report(ExportIssue::Changed, effect.span, detail);
        }
        let words = std::iter::once(name)
            .chain(
                args.iter()
                    .map(|argument| expression::command_word(argument)),
            )
            .collect::<Vec<_>>();
        self.write(&format!("<<{}>>", words.join(" ")));
    }

    fn branch(&mut self, branch: &Branch<'_>) {
        let command = match branch {
            Branch::If(condition) => format!("<<if {}>>", self.vocabulary.condition(condition)),
            Branch::Case {
                position,
                function,
                args,
                value,
                span,
            } => {
                let params = condition_parameters(self.request.schema, function);
                let call = self
                    .vocabulary
                    .call(function, args, params, YarnType::String, span);
                for detail in expression::quoted_losses(value) {
                    self.vocabulary.report(ExportIssue::Changed, span, detail);
                }
                let keyword = match position {
                    CasePosition::First => "if",
                    CasePosition::Later => "elseif",
                };
                format!("<<{keyword} {call} == {}>>", expression::quoted(value))
            }
            Branch::Otherwise => "<<else>>".to_owned(),
            Branch::End => "<<endif>>".to_owned(),
        };
        let opens = matches!(
            branch,
            Branch::If(_)
                | Branch::Case {
                    position: CasePosition::First,
                    ..
                }
        );
        if !opens {
            self.depth -= 1;
        }
        self.write(&command);
        if !matches!(branch, Branch::End) {
            self.depth += 1;
        }
    }

    fn end_prompt(&mut self) {}

    fn comment(&mut self, text: &str) {
        self.write(format!("// {text}").trim_end());
    }

    fn unreachable(&mut self, span: &SourceSpan) {
        self.vocabulary
            .report(ExportIssue::Changed, span, UNREACHABLE);
    }
}
