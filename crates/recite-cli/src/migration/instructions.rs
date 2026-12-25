//! `MIGRATION.md`, which says how to convert what an import left, for a person or a coding agent.
use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use recite_import::{ImportReport, ImportedSource, Location, Provenance, SourceMapping};

use super::Inputs;
use super::inputs::lexical;
use crate::error::CliError;
use crate::fs::{display_path, relative_to};
use crate::shell;

mod patterns;

use patterns::Pattern;

const INTRODUCTION: &str = include_str!("instructions/introduction.md");
const SCHEMA: &str = include_str!("instructions/schema.md");

/// A passage that's left as a `# TODO:` comment.
struct Passage<'a> {
    file: &'a ImportedSource,
    mapping: &'a SourceMapping,
    /// Its first line.
    text: String,
    reasons: Vec<String>,
    patterns: BTreeSet<Pattern>,
}

pub(super) struct Instructions<'a> {
    passages: Vec<Passage<'a>>,
    /// The command that compares the project with the files it came from.
    check: String,
}

impl<'a> Instructions<'a> {
    pub(super) const FILE_NAME: &'static str = "MIGRATION.md";

    /// None when nothing is left to convert. `has_own_schema` is whether the import was given a
    /// schema, which the project at `root` has a copy of.
    pub(super) fn new(
        root: &Path,
        report: &'a ImportReport,
        inputs: &Inputs,
        has_own_schema: bool,
    ) -> Result<Option<Self>, CliError> {
        let passages = report
            .files
            .iter()
            .flat_map(|file| {
                let written = file.source.lines().collect::<Vec<_>>();
                let mappings = file.mappings.iter();
                let left = mappings.filter(|mapping| mapping.construct == SourceMapping::TODO);
                left.map(move |mapping| Passage::new(report, file, &written, mapping))
            })
            .collect::<Vec<_>>();
        if passages.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self {
            passages,
            check: check(root, inputs, has_own_schema)?,
        }))
    }

    pub(super) const fn count(&self) -> usize {
        self.passages.len()
    }
}

impl<'a> Passage<'a> {
    fn new(
        report: &'a ImportReport,
        file: &'a ImportedSource,
        written: &[&str],
        mapping: &'a SourceMapping,
    ) -> Self {
        let lines = lines(&mapping.provenance);
        let items = report.items.iter().filter(|item| {
            matches!(item.construct.as_str(), "held_back" | "unread")
                && item.provenance.file == mapping.provenance.file
                && lines.contains(self::lines(&item.provenance).start())
        });
        // The comment has a line for each of the passage's.
        let line = |line: u32| {
            let after = usize::try_from(line - lines.start()).unwrap_or(usize::MAX);
            let line = written.get((mapping.generated_line - 1).saturating_add(after));
            let line = line.map_or("", |line| line.trim_start().trim_prefix('#').trim_start());
            line.trim_prefix("TODO:").trim()
        };
        let mut reasons = Vec::new();
        let mut patterns = BTreeSet::new();
        for item in items {
            let at = *self::lines(&item.provenance).start();
            let mut reason = item
                .diagnostic
                .compatibility_message()
                .unwrap_or_default()
                .to_owned();
            if at != *lines.start() {
                reason = format!("`{}`: {reason}", line(at));
            }
            if item.construct == "held_back" {
                patterns.extend(Pattern::of(line(at)));
            } else {
                reason.push_str(" You can also fix the script and import it again.");
            }
            if !reasons.contains(&reason) {
                reasons.push(reason);
            }
        }
        Self {
            file,
            mapping,
            text: line(*lines.start()).to_owned(),
            reasons,
            patterns,
        }
    }
}

fn lines(provenance: &Provenance) -> std::ops::RangeInclusive<u32> {
    match &provenance.location {
        Location::Text { span } => span.start.line()..=span.end.unwrap_or(span.start).line(),
        _ => 0..=0,
    }
}

/// `recite import --check`, to run in the project's folder.
fn check(root: &Path, inputs: &Inputs, has_own_schema: bool) -> Result<String, CliError> {
    let cwd = std::env::current_dir()?;
    let root = lexical(&cwd.join(root));
    let paths = inputs
        .paths()
        .map(|path| relative_to(&root, &lexical(&cwd.join(path))))
        .collect::<Vec<PathBuf>>();
    let mut words = vec!["recite import".to_owned()];
    words.extend(paths.iter().map(|path| shell::word(&display_path(path))));
    let is_yarn = |path: &PathBuf| {
        path.extension()
            .is_some_and(|extension| extension == "yarn")
    };
    if !paths.iter().all(is_yarn) {
        words.push("--from yarn".to_owned());
    }
    if has_own_schema {
        words.push("--schema schema.json".to_owned());
    }
    words.push("--check .".to_owned());
    Ok(words.join(" "))
}

impl fmt::Display for Instructions<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = match self.count() {
            1 => "1 passage".to_owned(),
            count => format!("{count} passages"),
        };
        let introduction = INTRODUCTION.replace("{count}", &count);
        formatter.write_str(&introduction.replace("{check}", &self.check))?;
        let mut file = None;
        for passage in &self.passages {
            if file != Some(&passage.file.path) {
                file = Some(&passage.file.path);
                write!(formatter, "\n### `{}`\n\n", passage.file.path)?;
            }
            writeln!(
                formatter,
                "- [ ] Line {}, in `{}`: {}",
                passage.mapping.generated_line,
                passage.mapping.generated_id,
                code(&passage.text),
            )?;
            for reason in &passage.reasons {
                writeln!(formatter, "  - {reason}")?;
            }
            for pattern in &passage.patterns {
                writeln!(
                    formatter,
                    "  - See [{0}](#{1})",
                    pattern.title(),
                    pattern.anchor()
                )?;
            }
        }
        let patterns = self.passages.iter().flat_map(|passage| &passage.patterns);
        let patterns = patterns.collect::<BTreeSet<_>>();
        if !patterns.is_empty() {
            formatter.write_str("\n## Patterns\n")?;
        }
        for pattern in patterns {
            write!(formatter, "\n{}", pattern.example())?;
        }
        write!(formatter, "\n{SCHEMA}")
    }
}

/// `text` as code in Markdown, whatever backticks it has.
fn code(text: &str) -> String {
    let mut fence = "`".to_owned();
    while text.contains(&fence) {
        fence.push('`');
    }
    let space = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{space}{text}{space}{fence}")
}
