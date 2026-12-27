//! Writes a document's files as Recite source.
use std::borrow::Cow;
use std::collections::BTreeMap;

use recite_core::ast::{END_DIVERT_TARGET, PLURAL_COUNT_BINDING};
use recite_core::lexical::{BIND_FIELD, PLURAL_FIELD, SPEAKER_FIELD};
use recite_core::{Indent, StableId, StatementHeader};

use super::statements::{ChoiceRecord, Echo, LineRecord, Placeholder, Statement, Target};
use super::values::{Call, Condition, Metadata, MetadataValue, Scalar};
use super::{BlockRecord, File, Origin};
use crate::builder::Generated;
use crate::{ImportedSource, Location, Provenance, SourceMapping};

/// Writes one file of a document.
pub(crate) struct Writer<'a> {
    input: &'a str,
    indent: Indent,
    /// The file each block is in.
    homes: &'a BTreeMap<&'a str, &'a str>,
    path: &'a str,
    block: &'a str,
    /// The speaker lines have without naming one.
    speaker: Option<&'a str>,
    /// Whether the project's schema gives placeholders their types.
    has_schema: bool,
    lines: usize,
    source: String,
    mappings: Vec<SourceMapping>,
    speakers: Vec<String>,
    default_block: Option<String>,
}

/// The file that each block is in.
pub(crate) fn homes<'a>(files: &'a [File<'_>]) -> BTreeMap<&'a str, &'a str> {
    files
        .iter()
        .flat_map(|file| {
            file.blocks
                .iter()
                .map(|block| (block.id.as_ref(), file.path.as_ref()))
        })
        .collect()
}

impl<'a> Writer<'a> {
    pub(crate) fn new(
        input: &'a str,
        indent: Indent,
        homes: &'a BTreeMap<&'a str, &'a str>,
        has_schema: bool,
    ) -> Self {
        Self {
            input,
            indent,
            homes,
            path: "",
            block: "",
            speaker: None,
            has_schema,
            lines: 0,
            source: String::new(),
            mappings: Vec::new(),
            speakers: Vec::new(),
            default_block: None,
        }
    }

    /// `pointer` is where `file` is in the document.
    pub(crate) fn file(mut self, file: &'a File<'_>, pointer: &str) -> Generated {
        self.path = &file.path;
        for comment in &file.comments {
            self.comment(0, comment);
        }
        for (index, block) in file.blocks.iter().enumerate() {
            if self.lines > 0 {
                self.write(0, "");
            }
            self.block(block, &format!("{pointer}/blocks/{index}"));
        }
        Generated {
            source: ImportedSource {
                file: self.input.to_owned(),
                path: self.path.to_owned(),
                source: self.source,
                mappings: self.mappings,
            },
            items: Vec::new(),
            speakers: self.speakers,
            default_block: self.default_block,
        }
    }

    fn block(&mut self, block: &'a BlockRecord<'_>, pointer: &str) {
        self.record("block", &block.id, &block.origin, pointer);
        self.block = &block.id;
        self.speaker = block.speaker.as_deref();
        let mut header = format!(":: {}", block.id);
        if block.default {
            header.push_str(" default");
            self.default_block = Some(block.id.to_string());
        }
        let speaker = self.speaker.map(|speaker| (SPEAKER_FIELD, speaker.into()));
        for (key, value) in speaker.into_iter().chain(metadata(&block.metadata)) {
            header.extend([" ", key, "=", &value]);
        }
        self.write(0, &header);
        self.statements(0, &block.statements, &format!("{pointer}/statements"));
    }

    fn statements(&mut self, depth: usize, statements: &[Statement<'_>], pointer: &str) {
        for (index, statement) in statements.iter().enumerate() {
            self.statement(depth, statement, &format!("{pointer}/{index}"));
        }
    }

    fn statement(&mut self, depth: usize, statement: &Statement<'_>, pointer: &str) {
        match statement {
            Statement::Line(line) => self.line(depth, line, pointer),
            Statement::Choice(choice) => self.choice(depth, choice, pointer),
            Statement::Jump { target } => self.jump(depth, target),
            Statement::If {
                condition,
                then,
                otherwise,
            } => {
                self.write(depth, &format!(":if {}", expression(condition)));
                self.statements(depth + 1, then, &format!("{pointer}/then"));
                if !otherwise.is_empty() {
                    self.write(depth, ":else");
                    self.statements(depth + 1, otherwise, &format!("{pointer}/else"));
                }
            }
            Statement::Match { call, cases } => {
                self.write(depth, &format!(":match {}", function(call)));
                for (index, case) in cases.iter().enumerate() {
                    let value = case.value.as_deref().unwrap_or("_");
                    self.write(depth + 1, &format!(":case {value}"));
                    let pointer = format!("{pointer}/cases/{index}/statements");
                    self.statements(depth + 2, &case.statements, &pointer);
                }
            }
            Statement::Effect { mode, call } => {
                self.write(depth, &format!("! {mode} {}", function(call)));
            }
            Statement::Comment { text } => self.comment(depth, text),
            Statement::Todo {
                passage,
                provenance,
            } => self.todo(depth, passage, provenance),
        }
    }

    fn line(&mut self, depth: usize, line: &LineRecord<'_>, pointer: &str) {
        self.record("line", &line.id, &line.origin, pointer);
        let mut header = StatementHeader::line();
        if let Some(speaker) = line.speaker.as_deref() {
            if Some(speaker) != self.speaker {
                header = header.field(SPEAKER_FIELD, speaker);
            }
            if !self.speakers.iter().any(|known| known == speaker) {
                self.speakers.push(speaker.to_owned());
            }
        }
        let count = line.plural.as_ref().map(|plural| plural.input.as_ref());
        let bindings = self.bindings(&line.placeholders, count);
        if let (true, Some(input)) = (bindings.is_empty(), count) {
            header = header.field(PLURAL_FIELD, input);
        }
        for binding in bindings {
            header = header.field(BIND_FIELD, binding);
        }
        self.header(depth, header, &line.metadata, &line.id);
        self.text(depth + 1, &line.text);
        if let Some(plural) = &line.plural {
            self.write(depth + 1, &format!("| {}", plural.text));
        }
        self.statements(depth + 1, &line.choices, &format!("{pointer}/choices"));
    }

    fn choice(&mut self, depth: usize, choice: &ChoiceRecord<'_>, pointer: &str) {
        self.record("choice", &choice.id, &choice.origin, pointer);
        let mut header = StatementHeader::choice();
        if let Some(reason) = &choice.reason {
            header = header.field("reason", reason);
        }
        if let Some(condition) = &choice.requires {
            header = header.field("requires", format!("({})", expression(condition)));
        }
        match &choice.echo {
            None => {}
            Some(Echo::SelectedText) => header = header.field("echo", "selected_text"),
            Some(Echo::Line(id)) => header = header.field("echo", format!("line({id})")),
        }
        for binding in self.bindings(&choice.placeholders, None) {
            header = header.field(BIND_FIELD, binding);
        }
        self.header(depth, header, &choice.metadata, &choice.id);
        self.text(depth + 1, &choice.text);
        self.jump(depth + 1, &choice.target);
    }

    /// A `bind=` value for each placeholder, when their names and types don't say it all, or none.
    /// `count` is a plural line's input.
    fn bindings(&self, placeholders: &[Placeholder<'_>], count: Option<&str>) -> Vec<String> {
        let is_needed = placeholders.iter().any(|placeholder| {
            placeholder.name != placeholder.input
                || (placeholder.value_type.is_some() && !self.has_schema)
        });
        if !is_needed {
            return Vec::new();
        }
        let count = count.filter(|_| {
            !placeholders
                .iter()
                .any(|placeholder| placeholder.name == PLURAL_COUNT_BINDING)
        });
        placeholders
            .iter()
            .map(|placeholder| {
                let value_type = placeholder.value_type.as_deref().unwrap_or("string");
                format!("({}:{value_type}=${})", placeholder.name, placeholder.input)
            })
            .chain(count.map(|input| format!("({PLURAL_COUNT_BINDING}:int=${input})")))
            .collect()
    }

    /// An ID that isn't valid is left out, so that validation reports the statement.
    fn header(
        &mut self,
        depth: usize,
        mut header: StatementHeader,
        entries: &Metadata<'_>,
        id: &str,
    ) {
        for (key, value) in metadata(entries) {
            header = header.field(key, value);
        }
        if let Ok(id) = StableId::new(id) {
            header = header.id(&id);
        }
        self.write(depth, &header.to_string());
    }

    fn jump(&mut self, depth: usize, target: &Target<'_>) {
        let target = match target.as_deref() {
            None => END_DIVERT_TARGET.into(),
            Some(block) => match self.homes.get(block) {
                Some(home) if *home != self.path || block == END_DIVERT_TARGET => {
                    Cow::Owned(format!("{home}::{block}"))
                }
                _ => Cow::Borrowed(block),
            },
        };
        self.write(depth, &format!("-> {target}"));
    }

    fn comment(&mut self, depth: usize, text: &str) {
        self.write(depth, format!("# {text}").trim_end());
    }

    fn todo(&mut self, depth: usize, passage: &[String], provenance: &Provenance) {
        self.mappings.push(SourceMapping {
            provenance: provenance.clone(),
            construct: SourceMapping::TODO.to_owned(),
            original_id: None,
            generated_id: self.block.to_owned(),
            generated_line: self.lines + 1,
        });
        let mut label = "TODO:";
        for line in passage {
            self.comment(depth, &format!("{label:5} {line}"));
            label = "";
        }
    }

    fn text(&mut self, depth: usize, text: &str) {
        for line in text.split('\n') {
            self.write(depth, line);
        }
    }

    fn write(&mut self, depth: usize, line: &str) {
        if !line.is_empty() {
            self.source.push_str(&self.indent.levels(depth));
            self.source.push_str(line);
        }
        self.source.push('\n');
        self.lines += 1 + line.bytes().filter(|byte| *byte == b'\n').count();
    }

    /// Notes what the next line written comes from.
    fn record(&mut self, construct: &str, id: &str, origin: &Origin, pointer: &str) {
        let (provenance, original_id) = match origin {
            Origin::Document => (
                Provenance {
                    file: self.input.to_owned(),
                    location: Location::Json {
                        pointer: pointer.to_owned(),
                    },
                    record_key: id.to_owned(),
                },
                Some(id.to_owned()),
            ),
            Origin::Text {
                provenance,
                original_id,
            } => (provenance.clone(), original_id.clone()),
            Origin::Added => return,
        };
        self.mappings.push(SourceMapping {
            provenance,
            construct: construct.to_owned(),
            original_id,
            generated_id: id.to_owned(),
            generated_line: self.lines + 1,
        });
    }
}

fn metadata<'m>(entries: &'m Metadata<'_>) -> impl Iterator<Item = (&'m str, Cow<'m, str>)> {
    entries.iter().map(|entry| {
        let value = match &entry.value {
            MetadataValue::Scalar(value) => scalar(value),
            MetadataValue::List(values) => {
                let values = values.iter().map(scalar).collect::<Vec<_>>();
                format!("[{}]", values.join(", ")).into()
            }
        };
        (entry.key.as_ref(), value)
    })
}

fn scalar<'s>(value: &'s Scalar<'_>) -> Cow<'s, str> {
    match value {
        Scalar::Identifier { identifier } => identifier.as_ref().into(),
        Scalar::String(text) => quoted(text).into(),
        Scalar::Integer(number) => number.to_string().into(),
        Scalar::Float(number) => float(*number).into(),
        Scalar::Boolean(value) => value.to_string().into(),
    }
}

/// Without an exponent, which a call's argument can't have.
fn float(number: f64) -> String {
    let mut digits = number.to_string();
    if !digits.contains('.') {
        digits.push_str(".0");
    }
    digits
}

fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' | '\\' => quoted.extend(['\\', character]),
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

fn function(call: &Call<'_>) -> String {
    let args = call
        .args
        .iter()
        .map(|arg| match &arg.parameter {
            Some(parameter) => format!("{parameter}={}", scalar(&arg.value)).into(),
            None => scalar(&arg.value),
        })
        .collect::<Vec<_>>();
    format!("{}({})", call.function, args.join(", "))
}

fn expression(condition: &Condition<'_>) -> String {
    let joined = |conditions: &[Condition<'_>], operator: &str| {
        let conditions = conditions.iter().map(nested).collect::<Vec<_>>();
        conditions.join(operator)
    };
    match condition {
        Condition::Call(call) => function(call),
        Condition::All(conditions) => joined(conditions, " and "),
        Condition::Any(conditions) => joined(conditions, " or "),
        Condition::Not(condition) => format!("not {}", nested(condition)),
    }
}

/// A condition inside another.
fn nested(condition: &Condition<'_>) -> String {
    match condition {
        Condition::All(_) | Condition::Any(_) => format!("({})", expression(condition)),
        Condition::Call(_) | Condition::Not(_) => expression(condition),
    }
}
