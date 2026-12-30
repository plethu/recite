use super::*;
use crate::conversion::{Finished, Format, Operation, Outcome};
use crate::shell::{
    conversion::{Choice, Step},
    opening::Output,
};
use tokio::sync::mpsc;

#[test]
fn conversion_confirmation_requires_a_report_and_export_keeps_the_current_draft() {
    let directory = test_support::project(SOURCE).unwrap();
    let mut writer = test_support::open(&directory).unwrap();
    writer.change(|model| {
        model.set_draft("A draft kept in Writer.".into());
        Ok(())
    });
    let mut shell = Shell::with_writer(writer);
    let (sender, mut jobs) = mpsc::unbounded_channel();
    shell.sender = Some(sender);
    shell.toggle_projects();
    shell.import_project();
    shell.edit_conversion_destination(directory.path().join("new").display().to_string());
    shell.confirm_conversion();
    assert!(
        jobs.try_recv().is_err(),
        "a destination without a report is insufficient"
    );
    shell.edit_conversion_source("dock.csv".into());
    shell.preview_conversion(Format::Csv);
    assert!(matches!(jobs.try_recv(), Ok(Job::Convert(_))));
    shell.accept_project_output(Output::ConversionFinished(Ok(Finished::Review(
        test_support::csv_review(Outcome::Exact).unwrap(),
    ))));
    shell.edit_conversion_destination("imported".into());
    shell.confirm_conversion();
    assert!(jobs.try_recv().is_err());
    assert!(
        shell
            .conversion
            .as_ref()
            .unwrap()
            .status()
            .unwrap()
            .contains("save your changes")
    );
    shell.cancel_conversion();
    shell.return_to_document();
    shell.writer.as_mut().unwrap().request_export_project();
    shell.apply_writer_requests();
    shell.preview_conversion(Format::Articy);
    shell.preview_conversion(Format::Csv);
    assert!(jobs.try_recv().is_err());
    shell.preview_conversion(Format::Json);
    let Job::Convert(job) = jobs.try_recv().unwrap() else {
        panic!("export preview must use the conversion worker");
    };
    assert!(matches!(
        job.operation,
        Operation::Preview(Some(Format::Json))
    ));
    assert_eq!(job.source.path, directory.path());
    let writer = shell.writer.as_ref().unwrap();
    assert_eq!(writer.session.model().draft(), "A draft kept in Writer.");
    assert_eq!(
        std::fs::read_to_string(directory.path().join("scene.recite")).unwrap(),
        SOURCE
    );
}

#[test]
fn import_keeps_the_report_if_the_worker_stops_before_opening_the_project() {
    let mut shell = Shell::empty();
    shell.import_project();
    shell.choose_conversion_input(Choice::File);
    let flow = shell.conversion.as_ref().unwrap();
    assert!(!flow.busy());
    assert!(flow.status().unwrap().contains("unavailable"));
    shell.edit_conversion_source("dock.csv".into());
    shell.preview_conversion(Format::Csv);
    assert!(!shell.conversion.as_ref().unwrap().busy());

    let (sender, mut jobs) = mpsc::unbounded_channel();
    shell.connect_project_worker(sender);
    shell.preview_conversion(Format::Csv);
    assert!(matches!(jobs.try_recv(), Ok(Job::Convert(_))));
    shell.accept_project_output(Output::ConversionFinished(Ok(Finished::Review(
        test_support::csv_review(Outcome::Partial).unwrap(),
    ))));
    shell.edit_conversion_destination("converted".into());
    shell.confirm_conversion();
    assert!(matches!(jobs.try_recv(), Ok(Job::Convert(_))));
    shell.accept_project_output(Output::ConversionFinished(Ok(Finished::Written(
        "converted".into(),
    ))));
    drop(jobs);
    shell.open_imported_project();
    let flow = shell.conversion.as_ref().unwrap();
    assert!(flow.status().unwrap().contains("worker stopped"));
    assert_eq!(flow.review().unwrap().outcome, Outcome::Partial);
    assert!(!flow.can_write());
    assert!(
        matches!(&flow.step, Step::Complete { path, .. } if path == std::path::Path::new("converted"))
    );
}

#[test]
fn browsing_and_cancelling_detection_does_not_reuse_the_previous_mapping() {
    let mut shell = Shell::empty();
    let (sender, mut jobs) = mpsc::unbounded_channel();
    shell.connect_project_worker(sender);
    shell.import_project();
    shell.edit_conversion_source("first.csv".into());
    shell.select_import_format(Format::Csv);
    shell.edit_conversion_mapping("old.json".into());
    shell.change_conversion_format();
    shell.choose_conversion_input(Choice::File);
    assert!(matches!(
        jobs.try_recv(),
        Ok(Job::ChooseConversionInput(Choice::File))
    ));
    assert!(!shell.conversion.as_ref().unwrap().can_cancel());
    shell.accept_project_output(Output::ConversionInput(None));
    assert_eq!(shell.conversion.as_ref().unwrap().source_text, "first.csv");
    shell.choose_conversion_input(Choice::Folder);
    assert!(matches!(
        jobs.try_recv(),
        Ok(Job::ChooseConversionInput(Choice::Folder))
    ));
    shell.accept_project_output(Output::ConversionInput(Some("second".into())));
    let Job::Convert(mut job) = jobs.try_recv().unwrap() else {
        panic!("detection")
    };
    assert!(matches!(job.operation, Operation::Preview(None)));
    assert!(job.source.mapping.is_none());
    let flow = shell.conversion.as_ref().unwrap();
    assert_eq!(flow.mapping, "");
    assert_eq!(flow.status(), Some("Detecting source format…"));
    shell.cancel_conversion();
    job.cancel.try_recv().unwrap();
    assert_eq!(
        shell.conversion.as_ref().unwrap().status(),
        Some("Cancelling conversion…")
    );
    shell.accept_project_output(Output::ConversionFinished(Ok(Finished::Cancelled)));
    shell.edit_conversion_source("third.csv".into());
    shell.detect_conversion_format();
    assert!(matches!(jobs.try_recv(), Ok(Job::Convert(_))));
    shell.accept_project_output(Output::ConversionFinished(Ok(Finished::Review(
        test_support::csv_review(Outcome::Partial).unwrap(),
    ))));
    let flow = shell.conversion.as_ref().unwrap();
    assert!(matches!(flow.step, Step::Confirm(Format::Csv)));
    assert!(!flow.can_write());
    shell.accept_project_output(Output::ConversionInput(Some("stale".into())));
    assert_eq!(shell.conversion.as_ref().unwrap().source_text, "third.csv");
}
