//! `save impact`: where players' saves resume after a dialogue patch.
//!
//! The classification is the runtime's own [`analyze_save_impact`], so this
//! command reports exactly what players' saves will do; it only renders it.

use std::collections::BTreeSet;
use std::io::Write;

use recite_runtime::resume::{SaveImpactReport, analyze_save_impact};
use serde_json::json;

mod render;

use render::{asset_json, write_text};
pub(super) use render::{level_name, reason_text};

use crate::args::{ReportFormat, SaveImpactArgs};
use crate::error::{CliError, SaveError};
use crate::i18n::{Messages, MsgId};
use recite_ui::UiArg;

use crate::assets::{self, DialogueBuild};
use recite_build::Baseline;
use recite_compiler::authoring::BuildControl;

pub(super) fn run(
    args: &SaveImpactArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let (candidate, baseline) = if let Some(baseline) = &args.baseline {
        let candidate = assets::load(&args.candidate, stderr, messages)?;
        (candidate, assets::load(baseline, stderr, messages)?)
    } else {
        let baseline = match &args.since {
            Some(reference) => Baseline::Revision(reference.clone()),
            None => assets::configured_baseline(&args.candidate)?,
        };
        let (baseline, candidate) = assets::beside(
            || {
                recite_build::load_baseline_dialogue(
                    &args.candidate,
                    &baseline,
                    &BuildControl::new(),
                )
            },
            || recite_build::load_dialogue(&args.candidate),
        );
        let candidate = candidate.map_err(|error| assets::reported(error, stderr, messages))?;
        let baseline = baseline.map_err(|error| assets::reported(error, stderr, messages))?;
        (candidate, baseline)
    };
    let impact = compare(baseline.as_ref(), candidate)?;
    let allowed = args
        .allow_fallback
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    // Counted for each asset, as each asset's report lists them.
    let unacknowledged = impact
        .iter()
        .map(|(assets, report)| {
            let points = report
                .fallbacks()
                .filter(|point| !allowed.contains(point.block_id.as_str()))
                .count();
            points * assets.len()
        })
        .sum::<usize>();

    match args.format {
        ReportFormat::Json => {
            let document = json!({
                "format_version": 1,
                "assets": impact
                    .iter()
                    .flat_map(|(assets, report)| {
                        assets.iter().map(|asset| asset_json(asset, report, &allowed))
                    })
                    .collect::<Vec<_>>(),
                "unacknowledged_fallbacks": unacknowledged,
            });
            serde_json::to_writer_pretty(&mut *stdout, &document)
                .map_err(|error| CliError::Io(error.into()))?;
            writeln!(stdout)?;
        }
        ReportFormat::Text => {
            if let Some((assets, report)) = &impact {
                for asset in assets {
                    write_text(stdout, messages, asset, report, &allowed)?;
                }
            }
        }
    }

    if args.check && unacknowledged > 0 {
        writeln!(
            stderr,
            "{}",
            messages.format(
                MsgId::CliSaveImpactUnacknowledged,
                [("count", UiArg::from(unacknowledged))]
            )
        )?;
        return Err(CliError::Diagnostics);
    }
    Ok(())
}

pub(super) fn write_reports(
    out: &mut dyn Write,
    messages: &Messages,
    baseline: &DialogueBuild,
    candidate: Option<DialogueBuild>,
) -> Result<(), CliError> {
    if let Some((assets, report)) = compare(Some(baseline), candidate)? {
        for asset in &assets {
            write_text(out, messages, asset, &report, &BTreeSet::new())?;
        }
    }
    Ok(())
}

/// Where saves from `baseline` resume in `candidate`, with the asset IDs the report applies to.
/// Every asset of a build holds the same dialogue, so one analysis covers them all.
fn compare(
    baseline: Option<&DialogueBuild>,
    candidate: Option<DialogueBuild>,
) -> Result<Option<(Vec<String>, SaveImpactReport)>, CliError> {
    let (Some(baseline), Some(candidate)) = (baseline, candidate) else {
        return match baseline.and_then(|baseline| baseline.assets().first()) {
            Some(asset) => Err(SaveError::MissingAsset {
                asset: asset.clone(),
            }
            .into()),
            None => Ok(None),
        };
    };
    if let Some(asset) = baseline.first_asset_missing_from(&candidate) {
        return Err(SaveError::MissingAsset {
            asset: asset.to_owned(),
        }
        .into());
    }
    let candidate = candidate.into_comparable(baseline.dialogue())?;
    let report = analyze_save_impact(baseline.dialogue(), &candidate)?;
    Ok(Some((baseline.assets().to_vec(), report)))
}
