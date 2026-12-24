//! Gungraun owns measurement and budgets; this tool rejects incomplete comparisons.
use std::collections::BTreeSet;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use recite_perf::{Scope, check_heap_peaks, check_summaries};

mod prepare;

#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Check {
        #[arg(value_enum)]
        scope: SelectedScope,
        summaries: PathBuf,
        /// The benchmark functions `prepare` left out of the control, one per line.
        #[arg(long)]
        new_cases: Option<PathBuf>,
    },
    /// Add the current private harness to an archived control workspace, and print the benchmark
    /// functions the control is too old to run.
    Prepare {
        candidate: PathBuf,
        control: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum SelectedScope {
    Pr,
    Full,
    Writer,
    BoundText,
    Authoring,
    Prose,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    match args.command {
        Command::Prepare { candidate, control } => {
            for case in prepare::workspace(&candidate, &control)? {
                println!("{case}");
            }
        }
        Command::Check {
            scope,
            summaries,
            new_cases,
        } => {
            let new_cases = match new_cases {
                Some(path) => std::fs::read_to_string(path)?
                    .lines()
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect(),
                None => BTreeSet::new(),
            };
            let scope = match scope {
                SelectedScope::Pr => Scope::Pr,
                SelectedScope::Full => Scope::Full,
                SelectedScope::Writer => Scope::Writer,
                SelectedScope::BoundText => Scope::BoundText,
                SelectedScope::Authoring => Scope::Authoring,
                SelectedScope::Prose => Scope::Prose,
            };
            check_summaries(BufReader::new(File::open(&summaries)?), scope, &new_cases)?;
            let profiles = summaries
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join("profiles");
            check_heap_peaks(
                BufReader::new(File::open(&summaries)?),
                &profiles,
                &new_cases,
            )?;
            println!("Every required workload has paired instruction and heap evidence.");
        }
    }
    Ok(())
}
