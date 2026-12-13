//! Compare a fresh capture with the signed-off baseline: pixels for review, accessibility for gates.
use super::Variant;
use super::record::MINIMUM_TARGET;
use image::{Rgba, RgbaImage};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

mod text;

/// A channel difference at or below this is antialiasing noise, not a change.
const TOLERANCE: u8 = 8;

#[derive(Default)]
pub(crate) struct Report {
    pub unchanged: usize,
    pub changed: Vec<(String, f64)>,
    pub missing: Vec<String>,
    pub added: Vec<String>,
    /// Accessibility losses against the baseline. Each one blocks sign-off until fixed.
    pub regressions: Vec<String>,
    /// Accessibility differences a reviewer must justify, such as a renamed control.
    pub review: Vec<String>,
}

/// A held target's smaller side may fall to its reference, capped at this many logical pixels per
/// unit of UI scale: a 32px control stays 32px, and a larger one may tighten to 32px.
const HELD_TARGET: f64 = 32.;

/// Each frame by name, with its entry's id and UI scale.
fn frames(manifest: &Value) -> BTreeMap<String, (String, f64, Value)> {
    let mut frames = BTreeMap::new();
    for entry in manifest["entries"].as_array().into_iter().flatten() {
        let id = entry["id"].as_str().unwrap_or("").to_owned();
        let scale = ui_scale(entry["variant"].as_str().unwrap_or(""));
        for frame in entry["frames"].as_array().into_iter().flatten() {
            let name = frame["name"].as_str().unwrap_or("").to_owned();
            frames.insert(name, (id.clone(), scale, frame.clone()));
        }
    }
    frames
}

/// The UI scale a gallery variant renders at, 1 for an unknown one.
fn ui_scale(variant: &str) -> f64 {
    Variant::ALL
        .iter()
        .find(|known| known.id == variant)
        .map_or(1., |known| f64::from(known.ui_scale) / 100.)
}

pub(crate) fn compare(current: &Path, manifest: &Value, baseline: &Path) -> Option<Report> {
    let saved: Value =
        serde_json::from_str(&fs::read_to_string(baseline.join("manifest.json")).ok()?).ok()?;
    let ran: BTreeSet<String> = manifest["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["id"].as_str().map(str::to_owned))
        .collect();
    let (before, after) = (frames(&saved), frames(manifest));
    let diffs = current.join("diff");
    if diffs.exists() {
        let _ = fs::remove_dir_all(&diffs);
    }
    let _ = fs::create_dir_all(&diffs);
    let mut report = Report::default();
    for (name, (entry, _, old)) in &before {
        if !ran.contains(entry) {
            continue;
        }
        let Some((_, scale, new)) = after.get(name) else {
            report.missing.push(name.clone());
            continue;
        };
        let file = |root: &Path, frame: &Value| root.join(frame["file"].as_str().unwrap_or(""));
        match pixels(
            &file(baseline, old),
            &file(current, new),
            &diffs.join(format!("{name}.webp")),
        ) {
            Some(0.) => report.unchanged += 1,
            Some(ratio) => report.changed.push((name.clone(), ratio)),
            None => report.changed.push((name.clone(), 1.)),
        }
        let read = |root: &Path, frame: &Value| -> Value {
            fs::read_to_string(root.join(frame["a11y"].as_str().unwrap_or("")))
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or(Value::Null)
        };
        accessibility(
            (name, *scale),
            (&read(baseline, old), &read(current, new)),
            (old, new),
            &mut report,
        );
    }
    report.added = after
        .keys()
        .filter(|name| !before.contains_key(*name))
        .cloned()
        .collect();
    write(current, &report);
    Some(report)
}

/// Fraction of pixels that changed, writing a highlighted diff when any did.
fn pixels(before: &Path, after: &Path, diff: &Path) -> Option<f64> {
    let before = image::open(before).ok()?.to_rgba8();
    let after = image::open(after).ok()?.to_rgba8();
    if before.dimensions() != after.dimensions() {
        return None;
    }
    let mut changed = 0_u64;
    let mut highlight = RgbaImage::new(after.width(), after.height());
    for ((x, y, new), old) in after.enumerate_pixels().zip(before.pixels()) {
        let moved = new
            .0
            .iter()
            .zip(old.0)
            .any(|(a, b)| a.abs_diff(b) > TOLERANCE);
        let faded = |channel: u8| u8::try_from(u16::from(channel) / 4 + 160).unwrap_or(u8::MAX);
        highlight.put_pixel(
            x,
            y,
            if moved {
                changed += 1;
                Rgba([230, 0, 140, 255])
            } else {
                Rgba([faded(new[0]), faded(new[1]), faded(new[2]), 255])
            },
        );
    }
    if changed > 0 {
        super::record::save_image(&highlight, diff);
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a frame has far fewer than 2^53 pixels"
    )]
    let changed = changed as f64;
    Some(changed / f64::from(after.width() * after.height()))
}

type Control = (String, String);

fn controls(snapshot: &Value) -> BTreeMap<Control, Vec<&Value>> {
    let mut controls: BTreeMap<Control, Vec<&Value>> = BTreeMap::new();
    for node in snapshot["nodes"].as_array().into_iter().flatten() {
        // Scroll containers follow content size; the controls inside them are what users name.
        let scrolling = matches!(node["role"].as_str(), Some("ScrollView" | "ScrollBar"));
        if node["interactive"].as_bool() == Some(true) && !scrolling {
            let key = (
                node["role"].as_str().unwrap_or("").to_owned(),
                node["label"].as_str().unwrap_or("").to_owned(),
            );
            controls.entry(key).or_default().push(node);
        }
    }
    controls
}

fn focused(snapshot: &Value) -> Option<Control> {
    snapshot["nodes"]
        .as_array()?
        .iter()
        .find(|node| node["focused"].as_bool() == Some(true))
        .map(|node| {
            (
                node["role"].as_str().unwrap_or("").to_owned(),
                node["label"].as_str().unwrap_or("").to_owned(),
            )
        })
}

fn describe(control: Option<&Control>) -> String {
    control.map_or_else(
        || "nothing".into(),
        |(role, label)| format!("{role} {label:?}"),
    )
}

fn size(node: &Value) -> Option<(f64, f64)> {
    let bounds = node["bounds"].as_array()?;
    let at = |index: usize| bounds.get(index).and_then(Value::as_f64);
    Some((at(2)? - at(0)?, at(3)? - at(1)?))
}

fn lint(frame: &Value) -> BTreeSet<String> {
    frame["lint"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        // Positions move with layout; the finding itself is what matters.
        .map(|finding| finding.split(" at [").next().unwrap_or(finding).to_owned())
        .collect()
}

/// Whether a target of `new` size is smaller than one of `old` size allows: under the reference
/// or 24px on either side, or, where the target is `held` at a UI scale, its smaller side under
/// the reference's, capped at 32px at that scale.
fn shrank((ow, oh): (f64, f64), (nw, nh): (f64, f64), held: Option<f64>) -> bool {
    nw < ow.min(MINIMUM_TARGET)
        || nh < oh.min(MINIMUM_TARGET)
        || held.is_some_and(|scale| nw.min(nh) < ow.min(oh).min(HELD_TARGET * scale) - 0.5)
}

/// The centre of `node`'s bounds.
fn centre(node: &Value) -> Option<(f64, f64)> {
    let bounds = node["bounds"].as_array()?;
    let edge = |index: usize| bounds.get(index)?.as_f64();
    Some((
        f64::midpoint(edge(0)?, edge(2)?),
        f64::midpoint(edge(1)?, edge(3)?),
    ))
}

/// The `before` and `after` nodes with the same text that are the same node: in reading order
/// where the frames hold as many, else each nearest its counterpart, so text that appears or goes
/// elsewhere in the frame doesn't pair the rest with strangers.
pub(super) fn pairs<'a>(before: &[&'a Value], after: &[&'a Value]) -> Vec<(&'a Value, &'a Value)> {
    if before.len() == after.len() {
        return before.iter().copied().zip(after.iter().copied()).collect();
    }
    let mut candidates = Vec::with_capacity(before.len() * after.len());
    for (old, &first) in before.iter().enumerate() {
        for (new, &second) in after.iter().enumerate() {
            let distance = centre(first)
                .zip(centre(second))
                .map_or(f64::INFINITY, |((x0, y0), (x1, y1))| {
                    (x1 - x0).hypot(y1 - y0)
                });
            candidates.push((distance, old, new));
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let (mut paired_before, mut paired_after) =
        (vec![false; before.len()], vec![false; after.len()]);
    let mut pairs = Vec::with_capacity(before.len().min(after.len()));
    for (_, old, new) in candidates {
        if !paired_before[old] && !paired_after[new] {
            paired_before[old] = true;
            paired_after[new] = true;
            pairs.push((before[old], after[new]));
        }
    }
    pairs
}

fn accessibility(
    (name, scale): (&str, f64),
    (before, after): (&Value, &Value),
    (old, new): (&Value, &Value),
    report: &mut Report,
) {
    let (was, now) = (focused(before), focused(after));
    if was.is_some() && was != now {
        report.review.push(format!(
            "{name}: keyboard focus is on {} instead of {}",
            describe(now.as_ref()),
            describe(was.as_ref())
        ));
    }
    let (before_snapshot, after_snapshot) = (before, after);
    let (before, after) = (controls(before), controls(after));
    for ((role, label), nodes) in &before {
        let Some(current) = after.get(&(role.clone(), label.clone())) else {
            report
                .review
                .push(format!("{name}: {role} {label:?} is gone or renamed"));
            continue;
        };
        if current.len() < nodes.len() {
            report.review.push(format!(
                "{name}: {role} {label:?} appears {} times, was {}",
                current.len(),
                nodes.len()
            ));
        }
        for (old, new) in pairs(nodes, current) {
            if old["focusable"] == json!(true) && new["focusable"] != json!(true) {
                report
                    .regressions
                    .push(format!("{name}: {role} {label:?} is no longer focusable"));
            }
            if old["disabled"] != json!(true) && new["disabled"] == json!(true) {
                report
                    .review
                    .push(format!("{name}: {role} {label:?} is now disabled"));
            }
            // A multiline field's height follows its text, so only the 24px floor holds it.
            let held = (role != "MultilineTextInput").then_some(scale);
            if let (Some((ow, oh)), Some((nw, nh))) = (size(old), size(new))
                && shrank((ow, oh), (nw, nh), held)
            {
                report.regressions.push(format!(
                    "{name}: {role} {label:?} target shrank from {ow}x{oh} to {nw}x{nh}"
                ));
            }
        }
    }
    text::shrinks(name, (before_snapshot, after_snapshot), report);
    let (was, now) = (lint(old), lint(new));
    for finding in now.difference(&was) {
        report
            .regressions
            .push(format!("{name}: new finding: {finding}"));
    }
}

fn write(root: &Path, report: &Report) {
    let mut text = String::from("# Writer gallery comparison\n\n");
    let _ = writeln!(
        text,
        "{} unchanged, {} changed, {} missing, {} new frames.\n",
        report.unchanged,
        report.changed.len(),
        report.missing.len(),
        report.added.len()
    );
    let section = |text: &mut String, title: &str, items: &[String]| {
        if items.is_empty() {
            return;
        }
        let _ = writeln!(text, "## {title}\n");
        for item in items {
            let _ = writeln!(text, "- {item}");
        }
        text.push('\n');
    };
    section(
        &mut text,
        "Accessibility regressions (never permitted)",
        &report.regressions,
    );
    section(
        &mut text,
        "Accessibility changes to justify",
        &report.review,
    );
    let changed: Vec<_> = report
        .changed
        .iter()
        .map(|(name, ratio)| format!("{name}: {:.2}% of pixels (diff/{name}.webp)", ratio * 100.))
        .collect();
    section(&mut text, "Visual changes", &changed);
    section(&mut text, "Missing frames", &report.missing);
    section(&mut text, "New frames", &report.added);
    let _ = fs::write(root.join("report.md"), text);
}
