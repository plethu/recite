//! `MIGRATION.md`, which says how to convert what an import left, for a person or an LLM.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};
use std::fs;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use recite_import::{ImportItem, ImportReport, ImportedSource};
use recite_import::{Location, MigrationFindingKind, MigrationRemedy, Provenance, SourceMapping};

use super::{Family, Inputs, yarn_project};
use crate::error::CliError;
use crate::fs::{display_path, relative_to};
use crate::shell;

mod guide;

use guide::{Guide, heading};

/// The whole file, apart from the patterns and the passages.
const TEMPLATE: &str = include_str!("instructions.md");
const SCHEMA: &str = "## Add to the schema\n";

/// What's wrong with each line of the files that were imported.
type Problems<'a> = BTreeMap<(&'a str, u32), Vec<&'a ImportItem>>;

/// A passage that's left as a `# TODO:` comment.
struct Passage<'a> {
    file: &'a ImportedSource,
    mapping: &'a SourceMapping,
    /// Its first line.
    text: &'a str,
    reasons: Vec<String>,
    patterns: BTreeSet<MigrationRemedy>,
}

pub(super) struct Instructions<'a> {
    guide: Guide,
    passages: Vec<Passage<'a>>,
    /// The command that compares the project with the files it came from.
    check: Check,
}

impl<'a> Instructions<'a> {
    pub(super) const FILE_NAME: &'static str = "MIGRATION.md";

    /// None when nothing is left to convert. `has_own_schema` is whether the import was given a
    /// schema, which the project at `root` has a copy of.
    pub(super) fn new(
        report: &'a ImportReport,
        inputs: &Inputs,
        has_own_schema: bool,
    ) -> Result<Option<Self>, CliError> {
        let Some(guide) = Guide::of(inputs.family) else {
            return Ok(None);
        };
        let mut problems = Problems::new();
        for item in &report.items {
            if item.migration_finding().is_some() {
                let line = *lines(&item.provenance).start();
                let at = (item.provenance.file.as_str(), line);
                problems.entry(at).or_default().push(item);
            }
        }
        let mut passages = Vec::new();
        for file in &report.files {
            let written = file.source.lines().collect::<Vec<_>>();
            for mapping in &file.mappings {
                if mapping.construct == SourceMapping::TODO {
                    passages.push(Passage::new(file, &written, mapping, &problems));
                }
            }
        }
        if passages.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self {
            guide,
            passages,
            check: Check::capture(inputs, has_own_schema)?,
        }))
    }

    pub(super) fn render(&self, root: &Path) -> Result<String, CliError> {
        let check = self.check.command(&absolute(root)?);
        Ok(fmt::from_fn(|formatter| self.formatter(formatter, &check)).to_string())
    }

    pub(super) const fn count(&self) -> usize {
        self.passages.len()
    }
}

impl<'a> Passage<'a> {
    fn new(
        file: &'a ImportedSource,
        written: &[&'a str],
        mapping: &'a SourceMapping,
        problems: &Problems<'_>,
    ) -> Self {
        let mut reasons = Vec::new();
        let mut patterns = BTreeSet::new();
        // The comment has a line for each of the passage's.
        let comment = written.iter().skip(mapping.generated_line - 1);
        let mut first = None;
        for (at, line) in lines(&mapping.provenance).zip(comment) {
            let text = line.trim_start().trim_prefix('#').trim_start();
            let text = text.trim_prefix("TODO:").trim();
            let is_first = first.is_none();
            first.get_or_insert(text);
            let problems = problems.get(&(mapping.provenance.file.as_str(), at));
            let problems = problems.map_or(&[][..], Vec::as_slice);
            for problem in problems {
                let mut reason = problem
                    .diagnostic
                    .compatibility_message()
                    .unwrap_or_default()
                    .to_owned();
                if !is_first {
                    reason = format!("{}: {reason}", code(text));
                }
                if let Some(finding) = problem.migration_finding() {
                    patterns.extend(finding.remedies());
                    if finding.kind == MigrationFindingKind::Unread {
                        reason.push_str(" You can also fix the script and import it again.");
                    }
                }
                reasons.push(reason);
            }
        }
        Self {
            file,
            mapping,
            text: first.unwrap_or_default(),
            reasons,
            patterns,
        }
    }
}

fn lines(provenance: &Provenance) -> RangeInclusive<u32> {
    match &provenance.location {
        Location::Text { span } => span.start.line()..=span.end.unwrap_or(span.start).line(),
        _ => 0..=0,
    }
}

/// `recite import --check`, to run in the project's folder.
struct Check {
    paths: Vec<PathBuf>,
    family: Option<Family>,
    has_own_schema: bool,
}

impl Check {
    fn capture(inputs: &Inputs, has_own_schema: bool) -> Result<Self, CliError> {
        let needs_family = inputs.named.iter().any(|path| {
            !yarn_project::is_project(path) && Family::of_path(path) != Some(inputs.family)
        });
        let paths = inputs
            .named
            .iter()
            .map(|path| absolute(path))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            paths,
            family: needs_family.then_some(inputs.family),
            has_own_schema,
        })
    }

    fn command(&self, root: &Path) -> String {
        let mut words = vec!["recite import".to_owned()];
        words.extend(
            self.paths
                .iter()
                .map(|path| shell::word(&display_path(&relative_to(root, path)))),
        );
        if let Some(family) = self.family.as_ref().and_then(ValueEnum::to_possible_value) {
            words.push(format!("--from {}", family.get_name()));
        }
        if self.has_own_schema {
            words.push("--schema schema.json".to_owned());
        }
        words.push("--check .".to_owned());
        words.join(" ")
    }
}

/// `path` with its folder's real place, so `..` from it leads where a shell would go. The file or
/// folder itself keeps its name, and might not exist yet.
fn absolute(path: &Path) -> Result<PathBuf, CliError> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let real = fs::canonicalize(folder).map_err(|source| CliError::Read {
        path: folder.to_owned(),
        source,
    })?;
    Ok(match path.file_name() {
        Some(name) => real.join(name),
        None => real,
    })
}

impl Instructions<'_> {
    fn formatter(&self, formatter: &mut fmt::Formatter<'_>, check: &str) -> fmt::Result {
        let (introduction, schema) = TEMPLATE.split_once(SCHEMA).ok_or(fmt::Error)?;
        let count = match self.count() {
            1 => "1 passage".to_owned(),
            count => format!("{count} passages"),
        };
        let ids = self.guide.ids();
        let introduction = [
            ("{count}", count.as_str()),
            ("{tool}", self.guide.tool),
            ("{ids}", &ids),
            ("{check}", check),
        ]
        .into_iter()
        .fold(introduction.to_owned(), |introduction, (name, text)| {
            introduction.replace(name, text)
        });
        formatter.write_str(&introduction)?;
        let mut file = None;
        for passage in &self.passages {
            if file != Some(&passage.file.path) {
                if file.is_some() {
                    formatter.write_char('\n')?;
                }
                file = Some(&passage.file.path);
                write!(formatter, "### `{}`\n\n", passage.file.path)?;
            }
            write!(formatter, "{passage}")?;
        }
        let used = self.passages.iter().flat_map(|passage| &passage.patterns);
        let used = used
            .filter_map(|&pattern| heading(pattern))
            .collect::<BTreeSet<_>>();
        formatter.write_char('\n')?;
        let mut sections = self.guide.patterns.split("\n## ");
        if let Some(title) = sections.next().filter(|_| !used.is_empty()) {
            writeln!(formatter, "#{title}")?;
        }
        for section in sections {
            let title = section.lines().next();
            if title.is_some_and(|title| used.contains(title)) {
                writeln!(formatter, "### {}\n", section.trim_end())?;
            }
        }
        write!(formatter, "{SCHEMA}{schema}")
    }
}

impl fmt::Display for Passage<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            formatter,
            "- [ ] Line {}, in `{}`: {}",
            self.mapping.generated_line,
            self.mapping.generated_id,
            code(self.text),
        )?;
        for reason in &self.reasons {
            writeln!(formatter, "  - {reason}")?;
        }
        for title in self.patterns.iter().filter_map(|&pattern| heading(pattern)) {
            let anchor = title.to_lowercase().replace(' ', "-");
            writeln!(formatter, "  - See [{title}](#{anchor})")?;
        }
        Ok(())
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
