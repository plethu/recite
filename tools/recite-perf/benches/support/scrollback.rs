use std::hint::black_box;
use std::num::NonZeroU64;

use recite_adapter::scrollback::{
    DisplayedText, HistoryBranchId, Occurrence, Retention, Scrollback,
};
use recite_core::{LineId, compiled::CompiledAssetId};

pub(super) const SHORT: usize = 32;
pub(super) const LONG: usize = 32_768;
const PAGE: usize = 16;
pub(super) const APPEND_INSTRUCTION_CEILING: u64 = 55_000;
pub(super) const RECENT_INSTRUCTION_CEILING: u64 = 27_000;
const OPERATIONS: usize = 64;
const TEXT: &str = "The night train is ready.";

pub(super) struct Workload {
    log: Scrollback,
    asset: CompiledAssetId,
    authored: LineId,
    latest: Occurrence,
    previous: Occurrence,
    limit: usize,
}

pub(super) fn setup(limit: usize) -> Workload {
    let mut log = Scrollback::new(
        HistoryBranchId::new(NonZeroU64::MIN),
        Retention::Latest { max_entries: limit },
    );
    let asset = must(CompiledAssetId::new("railway"));
    let authored = must(LineId::new("night_train"));
    for _ in 2..limit {
        append_line(&mut log, &asset, &authored);
    }
    let previous = append_line(&mut log, &asset, &authored);
    let latest = append_line(&mut log, &asset, &authored);
    Workload {
        log,
        asset,
        authored,
        latest,
        previous,
        limit,
    }
}

fn append_line(log: &mut Scrollback, asset: &CompiledAssetId, authored: &LineId) -> Occurrence {
    must(log.record_line(
        log.presentation(),
        asset.clone(),
        authored.clone(),
        DisplayedText::new(TEXT, None),
    ))
}

pub(super) fn append(workload: &mut Workload) {
    for _ in 0..OPERATIONS {
        workload.latest = black_box(append_line(
            &mut workload.log,
            &workload.asset,
            &workload.authored,
        ));
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct RecentPage {
    entries: usize,
    bytes: usize,
    first: Option<Occurrence>,
}

pub(super) fn page(workload: &Workload) -> RecentPage {
    let mut read = RecentPage {
        entries: 0,
        bytes: 0,
        first: None,
    };
    for _ in 0..OPERATIONS {
        let mut page = must(
            workload
                .log
                .backward(Some(black_box(workload.latest)), PAGE),
        );
        if let Some(entry) = page.next() {
            read.first = Some(black_box(entry.occurrence()));
            read.entries += 1;
            read.bytes += black_box(entry.displayed().text.len());
        }
        for entry in page {
            read.entries += 1;
            read.bytes += black_box(entry.displayed().text.len());
        }
    }
    read
}

pub(super) fn validate_append(
    Workload {
        log, latest, limit, ..
    }: Workload,
) {
    assert_eq!(must(log.forward(None, usize::MAX)).count(), limit);
    assert_eq!(
        must(log.backward(None, 1))
            .next()
            .map(|entry| entry.occurrence()),
        Some(latest)
    );
    assert_eq!(must(log.get(latest)).displayed().text, TEXT);
}

pub(super) fn validate_page((workload, result): (Workload, RecentPage)) {
    assert_eq!(
        result,
        RecentPage {
            entries: OPERATIONS * PAGE,
            bytes: OPERATIONS * PAGE * TEXT.len(),
            first: Some(workload.previous),
        }
    );
    validate_append(workload);
}

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("fixed scrollback workload: {error}"))
}
