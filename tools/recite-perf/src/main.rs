//! Gungraun owns measurement and budgets; this tool rejects incomplete comparisons.
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use recite_perf::{DecodeAssetSizes, Scope, Uncompared, check_heap_peaks, check_summaries};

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
        /// Which dialogue sources the control could read, as the `source_reads` example prints them.
        #[arg(long)]
        source_reads: Option<PathBuf>,
        /// The candidate's compiler allocation report with encoded asset lengths.
        #[arg(long, required_if_eq_any([("scope", "pr"), ("scope", "full")]))]
        compiler_allocations: Option<PathBuf>,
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
            source_reads,
            compiler_allocations,
        } => {
            let mut uncompared = Uncompared::default();
            if let Some(path) = new_cases {
                uncompared = uncompared.with_functions(BufReader::new(File::open(path)?))?;
            }
            if let Some(path) = source_reads {
                uncompared = uncompared.with_refused_sources(BufReader::new(File::open(path)?))?;
            }
            let scope = match scope {
                SelectedScope::Pr => Scope::Pr,
                SelectedScope::Full => Scope::Full,
                SelectedScope::Writer => Scope::Writer,
                SelectedScope::BoundText => Scope::BoundText,
                SelectedScope::Authoring => Scope::Authoring,
                SelectedScope::Prose => Scope::Prose,
            };
            let decode_assets = match compiler_allocations {
                Some(path) => DecodeAssetSizes::read(BufReader::new(File::open(path)?))?,
                None => DecodeAssetSizes::default(),
            };
            check_summaries(
                BufReader::new(File::open(&summaries)?),
                scope,
                &uncompared,
                &decode_assets,
            )?;
            let profiles = summaries
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join("profiles");
            check_heap_peaks(
                BufReader::new(File::open(&summaries)?),
                &profiles,
                &uncompared,
            )?;
            println!("Every required workload has its instruction and heap evidence.");
        }
    }
    Ok(())
}
