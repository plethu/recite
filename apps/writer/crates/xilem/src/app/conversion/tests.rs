use super::*;
use crate::app::tests::gallery_page;
use crate::tests::support::mounted::{Drive, Logic, Query, ViewHarness, mount};
use recite_writer_app::{
    conversion::{Finished, Operation},
    shell::{Job, opening::Output},
    test_support::csv_review,
};
use tokio::sync::mpsc;
use xilem::masonry::accesskit::{Live, Role};

fn reply(view: &mut ViewHarness<App, impl Logic<App>>, result: Finished) {
    view.state_mut()
        .accept_project_output(Output::ConversionFinished(Ok(result)));
    view.settle();
}

fn announces(view: &mut ViewHarness<App, impl Logic<App>>, message: &str) {
    view.get(
        Query::new()
            .role(Role::Status)
            .name(message)
            .matching(|node| node.data().live() == Some(Live::Polite)),
    );
}

#[test]
fn mapped_import_keeps_findings_until_the_writer_confirms_the_latest_review() {
    let mut view = mount(App::empty(), gallery_page);
    let (sender, mut jobs) = mpsc::unbounded_channel();
    view.state_mut().sender = Some(sender);
    view.activate("Import from another tool…");
    view.type_text("Source file or folder", "dock.csv");
    view.activate("CSV");
    view.type_text("Field mapping JSON", "mapping.json");
    view.activate("Preview conversion");
    let Job::Convert(job) = jobs.try_recv().unwrap() else {
        panic!("preview")
    };
    assert_eq!(job.source.mapping.unwrap().to_str(), Some("mapping.json"));
    assert!(matches!(
        job.operation,
        Operation::Preview(Some(Format::Csv))
    ));
    reply(
        &mut view,
        Finished::Review(csv_review(Outcome::Invalid).unwrap()),
    );
    assert!(view.shows_text("Conversion could not continue"));
    announces(&mut view, "Conversion could not continue");
    assert!(!view.shows_text("New destination folder"));
    view.activate("Preview again");
    assert!(matches!(jobs.try_recv(), Ok(Job::Convert(_))));
    reply(
        &mut view,
        Finished::Review(csv_review(Outcome::Partial).unwrap()),
    );
    assert!(view.shows_text("Translations · fr"));
    assert!(view.shows_text("dock.csv · row 2, column 2"));
    view.activate("Next finding");
    assert!(view.shows_text("Finding 2 of 2"));
    view.get(Query::new().role(Role::Status).name_matching(|name| {
        name.contains("Finding 2 of 2") && name.contains("The row has no dialogue.")
    }));
    assert!(view.shows_text("dock.csv · row 4, column 2"));
    assert!(view.shows_text("Check the speaker column."));
    view.activate("Previous finding");
    assert!(view.shows_text("Finding 1 of 2"));
    view.type_text("New destination folder", "new-project");
    view.activate("Import with reported changes");
    let Job::Convert(job) = jobs.try_recv().unwrap() else {
        panic!("write")
    };
    assert!(matches!(job.operation, Operation::Write { .. }));
    reply(
        &mut view,
        Finished::Changed(csv_review(Outcome::Exact).unwrap()),
    );
    assert!(view.shows_text("The report changed"));
    assert!(view.shows_text("No conversion losses found"));
    assert!(jobs.try_recv().is_err());
    view.activate("Import to new folder");
    assert!(matches!(jobs.try_recv(), Ok(Job::Convert(_))));
    reply(&mut view, Finished::Written("new-project".into()));
    assert!(view.shows_text("Imported project"));
    announces(&mut view, "Imported project");
    view.activate("Open imported project");
    assert!(matches!(jobs.try_recv(), Ok(Job::Open(_))));
    assert!(view.state().conversion.is_none());
}

#[test]
fn import_source_selection_can_be_cancelled_or_overridden_before_preview() {
    let mut view = mount(App::empty(), gallery_page);
    let (sender, mut jobs) = mpsc::unbounded_channel();
    view.state_mut().sender = Some(sender);
    view.activate("Import from another tool…");
    view.activate("Choose folder…");
    assert!(matches!(
        jobs.try_recv(),
        Ok(Job::ChooseConversionInput(Choice::Folder))
    ));
    view.state_mut()
        .accept_project_output(Output::ConversionInput(None));
    view.settle();
    assert!(jobs.try_recv().is_err());
    view.activate("Choose file…");
    assert!(matches!(
        jobs.try_recv(),
        Ok(Job::ChooseConversionInput(Choice::File))
    ));
    view.state_mut()
        .accept_project_output(Output::ConversionInput(Some("story.csv".into())));
    view.settle();
    assert!(view.shows_text("Detecting source format"));
    let Job::Convert(job) = jobs.try_recv().unwrap() else {
        panic!("detection")
    };
    assert!(matches!(job.operation, Operation::Preview(None)));
    reply(
        &mut view,
        Finished::Review(csv_review(Outcome::Exact).unwrap()),
    );
    assert!(view.shows_text("Source format · CSV"));
    view.activate("Change format");
    view.replace_text("Source file or folder", "story.ink");
    view.activate("Detect format");
    let Job::Convert(mut job) = jobs.try_recv().unwrap() else {
        panic!("second detection")
    };
    assert_eq!(job.source.path.to_str(), Some("story.ink"));
    view.activate("Cancel");
    job.cancel.try_recv().unwrap();
    reply(&mut view, Finished::Cancelled);
    assert!(view.shows_text("Conversion cancelled"));
    announces(&mut view, "Conversion cancelled.");
    view.activate("Ink");
    assert!(view.shows_text("Source format · Ink"));
    assert!(!view.shows_text("Field mapping JSON"));
    view.activate("Cancel");
    assert!(view.state().conversion.is_none());
    assert!(jobs.try_recv().is_err());
}
