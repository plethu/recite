use recite_adapter::scrollback::{
    DisplayedText, Retention, Scrollback, ScrollbackError, ScrollbackSave,
};
use recite_core::{LineId, compiled::CompiledAssetId};

use super::{TestResult, branch};

#[test]
fn reloading_an_earlier_save_never_aliases_future_handles() -> TestResult {
    let mut log = Scrollback::new(branch(1), Retention::Latest { max_entries: 0 });
    let id = CompiledAssetId::new("station")?;
    let authored = LineId::new("greeting")?;
    let json = serde_json::to_vec(&log.save())?;
    let saved: ScrollbackSave = serde_json::from_slice(&json)?;
    assert_eq!(
        saved.open(branch(1), Retention::All).unwrap_err(),
        ScrollbackError::ReusedBranch
    );
    let discarded = log.record_line(
        log.presentation(),
        id.clone(),
        authored.clone(),
        DisplayedText::new("discarded", None),
    )?;
    assert_eq!(log.get(discarded), Err(ScrollbackError::StaleOccurrence));
    log.set_retention(Retention::Latest { max_entries: 1 });
    let future = log.record_line(
        log.presentation(),
        id.clone(),
        authored.clone(),
        DisplayedText::new("future", None),
    )?;
    let saved: ScrollbackSave = serde_json::from_slice(&json)?;
    let mut fork = saved.open(branch(2), Retention::All)?;
    for text in ["past", "new future"] {
        fork.record_line(
            fork.presentation(),
            id.clone(),
            authored.clone(),
            DisplayedText::new(text, None),
        )?;
    }
    assert_eq!(fork.get(future), Err(ScrollbackError::StaleOccurrence));
    assert_eq!(
        fork.backward(None, 1)?.next().unwrap().displayed().text,
        "new future"
    );
    Ok(())
}

#[test]
fn rejects_malformed_independent_saves() -> TestResult {
    let mut log = Scrollback::new(branch(1), Retention::All);
    let id = CompiledAssetId::new("station")?;
    let authored = LineId::new("greeting")?;
    for _ in 0..2 {
        log.record_line(
            log.presentation(),
            id.clone(),
            authored.clone(),
            DisplayedText::new("text", None),
        )?;
    }
    let valid = serde_json::to_value(log.save())?;
    for (path, invalid) in [
        ("/version", 2.into()),
        ("/branch", 0.into()),
        ("/next", 2.into()),
        ("/entries/1/occurrence/position", 1.into()),
        ("/entries/1/occurrence/branch", 2.into()),
        ("/entries/0/authored/line/id", "".into()),
        ("/entries/0/authored/line/asset", "".into()),
        ("/entries/0/displayed/locale", " ".into()),
    ] {
        let mut corrupted = valid.clone();
        *corrupted.pointer_mut(path).expect(path) = invalid;
        assert!(
            serde_json::from_value::<ScrollbackSave>(corrupted).is_err(),
            "{path}"
        );
    }
    Ok(())
}
