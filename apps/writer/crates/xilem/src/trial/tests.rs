use super::super::{Phase, Writer};
use super::*;
use crate::tests::support::writer::{Writing, mount_writer};
use crate::tests::support::{self, open, project};
use crate::{
    attention::{Pane, PaneMotion},
    map::Workspace,
};
use preparation::{Outcome, Preparation};
use recite_runtime::{EffectAck, preview::PreviewEvent};
use recite_writer_session::PageIndex;
use recite_writer_session::preview::Request;
use recite_writer_session::preview::trace::{FieldIndex, Place, RecordIndex, ValuePosition};
use std::sync::{Arc, mpsc};
use tokio::sync::mpsc as async_mpsc;

const SOURCE: &str = ":: start default\n> @ffee6p8\n  Hello.\n-> END\n";

fn begin(writer: &mut Writer) -> Result<Arc<Request>, Box<dyn std::error::Error>> {
    let (sender, mut requests) = async_mpsc::unbounded_channel();
    writer.trial.sender = Some(sender);
    writer.start_trial();
    let request = requests.try_recv()?;
    writer.start_trial();
    assert!(requests.try_recv().is_err(), "only one preparation may run");
    Ok(request)
}

fn finish(
    writer: &mut Writer,
    request: Arc<Request>,
) -> Result<Option<Retired>, Box<dyn std::error::Error>> {
    let result = request.prepare(&CancellationToken::new());
    let (receipt, returned) = mpsc::sync_channel(1);
    writer.accept_trial(Output {
        request,
        result,
        receipt,
    });
    assert!(!writer.trial.busy());
    Ok(returned.recv()?.1)
}

fn install(writer: &mut Writer) -> Result<(), Box<dyn std::error::Error>> {
    let request = begin(writer)?;
    assert!(finish(writer, request)?.is_none());
    assert!(
        writer.session.model().preview_page().is_some(),
        "successful preview fixture: {}",
        writer.trial.status
    );
    Ok(())
}

#[test]
fn cancelled_or_obsolete_preparations_never_replace_the_running_trial() {
    let directory = project(SOURCE).unwrap();
    let mut writer = open(&directory).unwrap();
    install(&mut writer).unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut navigation) = async_mpsc::unbounded_channel();
    writer.navigation.sender = Some(sender);
    writer.navigation.runtime = Some(runtime.handle().clone());
    for invalidate in 0..4 {
        let request = begin(&mut writer).unwrap();
        match invalidate {
            0 => writer.trial.cancel(),
            1 => recite_writer_app::test_support::set_phase(&mut writer, Phase::ConfirmClose),
            2 => writer.change(|model| {
                model.set_draft("Draft".into());
                Ok(())
            }),
            _ => {
                writer.reload();
                support::finish_navigation(&mut writer, &mut navigation).unwrap();
            }
        }
        assert!(matches!(
            finish(&mut writer, request).unwrap(),
            Some(Retired::Prepared(_))
        ));
        if invalidate != 3 {
            assert_eq!(
                writer.session.model().preview_page().unwrap().text,
                "Hello."
            );
        }
        assert!(
            !writer.trial.failed(),
            "cancellation or stale output is not an input validation failure"
        );
        recite_writer_app::test_support::set_phase(&mut writer, Phase::Writing);
        writer.change(|model| {
            model.discard();
            Ok(())
        });
    }
}

#[test]
fn successful_restart_returns_the_old_run_to_the_worker_and_failure_preserves_it() {
    let directory = project(SOURCE).unwrap();
    let mut writer = open(&directory).unwrap();
    install(&mut writer).unwrap();
    writer.trial.trace.place = Place::Value(ValuePosition {
        record: RecordIndex::new(0),
        field: FieldIndex::new(2),
        part: PageIndex::FIRST,
    });
    let request = begin(&mut writer).unwrap();
    assert!(matches!(
        finish(&mut writer, request).unwrap(),
        Some(Retired::Preview(_))
    ));
    assert!(matches!(
        writer.trial.trace.place,
        Place::List {
            page: PageIndex::FIRST
        }
    ));
    writer.trial.trace.place = Place::Value(ValuePosition {
        record: RecordIndex::new(0),
        field: FieldIndex::new(2),
        part: PageIndex::FIRST,
    });
    let request = begin(&mut writer).unwrap();
    let (receipt, returned) = mpsc::sync_channel(1);
    writer.accept_trial(Output {
        request,
        result: Err("Could not prepare".into()),
        receipt,
    });
    assert!(returned.recv().unwrap().1.is_none());
    assert!(matches!(
        writer.trial.trace.place,
        Place::Value(ValuePosition { field, .. }) if field == FieldIndex::new(2)
    ));
    assert_eq!(
        writer.trial.status,
        "Could not prepare\nThe running preview below is unchanged."
    );
    assert_eq!(
        writer.session.model().preview_page().unwrap().text,
        "Hello."
    );
    writer.trial.sender = None;
    writer.start_trial();
    assert!(writer.trial.status.contains("unavailable"));
    assert!(writer.trial.failed());
    let (sender, requests) = async_mpsc::unbounded_channel();
    drop(requests);
    writer.trial.sender = Some(sender);
    writer.start_trial();
    assert!(writer.trial.status.contains("stopped"));
    assert!(writer.trial.failed());
    writer.change(|model| {
        model.set_draft("Unapplied".into());
        Ok(())
    });
    writer.start_trial();
    assert!(writer.unfinished_trial_edit().is_some());
    assert!(!writer.trial.failed());
    assert!(!writer.trial.busy());
}

#[test]
fn native_preview_actions_play_choices_conditions_effects_and_keep_authoring_undo() {
    let source = ":: start default\n> @ffee6p8\n  Hello.\n? @rthh7ab\n  Choose the branch\n  -> branch\n:: branch\n:if trusts(player)\n  > @bqyvpqq\n    Yes.\n:else\n  > @z0g6c80\n    No.\n! blocking overlay(work)\n-> END\n";
    let directory = project(source).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    install(mounted.state_mut()).unwrap();
    mounted.click(&["Continue preview", "Choose the branch", "Use true"]);
    assert_eq!(
        mounted.state().session.model().preview_page().unwrap().text,
        "Yes."
    );
    mounted.click(&["Continue preview", "Acknowledge effect", "Continue preview"]);
    assert!(
        mounted
            .state()
            .session
            .model()
            .preview_page()
            .unwrap()
            .ended
    );
    assert!(!mounted.state().session.dirty(), "playback is transient");
    mounted.state_mut().change(|model| {
        model.set_draft("Accepted.".into());
        model.apply()
    });
    assert!(mounted.state().session.model().preview_stale());
    assert!(
        mounted
            .texts()
            .iter()
            .any(|label| label.contains("older inputs"))
    );
    mounted.click(&["Return to writing", "Undo applied"]);
    assert!(!mounted.state().trial.visible);
    assert_eq!(mounted.state().session.model().draft(), "Hello.");
}

#[test]
fn enum_condition_and_effect_failure_use_the_existing_runtime_contract() {
    let source = ":: start default\n:match mood(player)\n  :case calm\n    > @ffee6p8\n      Calm.\n  :case _\n    > @rthh7ab\n      Other.\n! blocking overlay(work)\n-> END\n";
    let directory = project(source).unwrap();
    let mut writer = open(&directory).unwrap();
    install(&mut writer).unwrap();
    writer.trial.enum_value = "calm".into();
    let mut mounted = mount_writer(writer);
    mounted.click(&["Use value", "Continue preview", "Report effect failure"]);
    assert!(
        mounted
            .state()
            .session
            .model()
            .preview_events()
            .iter()
            .any(|event| matches!(event,
                PreviewEvent::EffectAcknowledged { ack: EffectAck::Failed { reason }, .. }
                    if reason == "Simulated preview failure"
            ))
    );
    assert!(!mounted.state().session.dirty());
}

#[derive(Debug)]
struct Results(mpsc::SyncSender<xilem::core::SendMessage>);

impl xilem::core::RawProxy for Results {
    fn send_message(
        &self,
        _path: Arc<[xilem::core::ViewId]>,
        message: xilem::core::SendMessage,
    ) -> Result<(), xilem::core::ProxyError> {
        self.0
            .send(message)
            .map_err(|error| xilem::core::ProxyError::DriverFinished(error.0))
    }
    fn dyn_debug(&self) -> &dyn std::fmt::Debug {
        self
    }
}

#[test]
fn native_worker_waits_for_disposal_receipts_and_exits_when_its_owner_disconnects() {
    let directory = project(SOURCE).unwrap();
    let mut writer = open(&directory).unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (results, waiting) = mpsc::sync_channel(1);
    let proxy = MessageProxy::new(Arc::new(Results(results)), Arc::from([]));
    let (sender, requests) = async_mpsc::unbounded_channel();
    writer.trial.sender = Some(sender);
    let worker = runtime.spawn(serve(proxy, requests));
    for _ in 0..20 {
        writer.start_trial();
        let output = waiting
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .downcast::<Output>()
            .unwrap();
        assert!(output.result.is_ok());
        writer.start_trial();
        assert!(
            waiting.try_recv().is_err(),
            "busy state bounds queued compilation"
        );
        writer.accept_trial(*output);
        assert_eq!(
            writer.session.model().preview_page().unwrap().text,
            "Hello."
        );
    }
    writer.trial.sender = None;
    runtime.block_on(worker).unwrap();
    // A proxy whose window has gone: its results have no one to receive them.
    let (gone, _) = mpsc::sync_channel(1);
    let proxy = MessageProxy::new(Arc::new(Results(gone)), Arc::from([]));
    let (sender, requests) = async_mpsc::unbounded_channel();
    sender
        .send(Arc::new(
            Request::capture(
                writer.session.model(),
                recite_writer_session::preview::Inputs::default(),
                None,
            )
            .unwrap(),
        ))
        .unwrap();
    drop(sender);
    runtime.block_on(serve(proxy, requests));
}

#[path = "tests/bounds/tests.rs"]
mod bounds;

#[path = "tests/inputs/tests.rs"]
mod inputs;

#[path = "tests/workflow/tests.rs"]
mod workflow;

#[path = "tests/presentation/tests.rs"]
mod presentation;

#[path = "tests/controls/tests.rs"]
mod controls;

#[path = "tests/review/tests.rs"]
mod review;

#[path = "tests/recovery/tests.rs"]
mod recovery;

#[path = "tests/fixture/tests.rs"]
mod fixture;
