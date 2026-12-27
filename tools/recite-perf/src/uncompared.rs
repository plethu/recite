//! The cases a control can't run, which are measured on the candidate alone.
use std::collections::BTreeSet;
use std::io::BufRead;

use gungraun_summary::v7::BenchmarkSummary;
use serde::{Deserialize, Serialize};

/// Whether one build could read the dialogue source some cases measure.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct SourceRead {
    /// The bench target.
    pub bench: String,
    /// The case's name within each of the target's benchmark functions.
    pub case: String,
    pub source: String,
    /// Why the build refused the source.
    pub refusal: Option<String>,
}

/// The cases that have no control to compare with.
#[derive(Clone, Debug, Default)]
pub struct Uncompared {
    functions: BTreeSet<String>,
    cases: BTreeSet<(String, String)>,
}

impl Uncompared {
    /// Benchmark functions left out of the control's harness, one per line.
    pub fn with_functions(mut self, reader: impl BufRead) -> std::io::Result<Self> {
        for line in reader.lines() {
            let line = line?;
            if !line.is_empty() {
                self.functions.insert(line);
            }
        }
        Ok(self)
    }

    /// The cases whose source the control refused, from its [`SourceRead`] lines.
    pub fn with_refused_sources(mut self, reader: impl BufRead) -> serde_json::Result<Self> {
        for read in serde_json::Deserializer::from_reader(reader).into_iter::<SourceRead>() {
            let read = read?;
            if read.refusal.is_some() {
                self.cases.insert((read.bench, read.case));
            }
        }
        Ok(self)
    }

    pub(crate) fn contains(&self, summary: &BenchmarkSummary) -> bool {
        let bench = summary
            .benchmark_file
            .file_stem()
            .and_then(|stem| stem.to_str());
        self.functions.contains(&summary.function_name)
            || bench
                .zip(summary.id.as_deref())
                .is_some_and(|(bench, case)| {
                    self.cases.contains(&(bench.to_owned(), case.to_owned()))
                })
    }
}
