//! Running sessions moved onto patched revisions without going through a save.

use recite_runtime::{
    DialogueError, DialogueEvent, EffectAck, acknowledge_effect, next,
    resume::{ResumeLevel, ResumeOptions, SessionResume, reload_session, resume_session},
    snapshot::snapshot_session,
};

use super::support::*;

/// A reload must land exactly where saving and resuming would.
#[test]
fn a_reload_agrees_with_a_save_at_every_point() {
    let base = compile(BASE);
    let options = ResumeOptions::new();
    let patches = [
        compile(BASE),
        compile_with(BASE, OTHER, "0.0.2"),
        edited("  Second.\n", "  Second, corrected.\n"),
        edited("> @l_intro\n", "> @l_first\n  First.\n> @l_intro\n"),
        edited("  ? @c_leave\n    Leave.\n    -> END\n", ""),
        edited("> @l_tired\n      Tired.\n", "> @l_weary\n      Weary.\n"),
        compile(
            &BASE
                .replace(":: work\n", ":: chores\n")
                .replace("-> work", "-> chores"),
        ),
    ];
    for (number, patched) in patches.iter().enumerate() {
        for point in ALL_POINTS {
            let session = drive(&base, point);
            let before = session.clone();
            let saved = snapshot_session(&base, &session).expect("saves");
            let reloaded = reload_session(&base, &session, patched, &options).expect("reloads");
            let resumed = resume_session(patched, saved, &options).expect("resumes");
            assert_eq!(session, before, "the running session is left as it was");
            match (reloaded, resumed) {
                (
                    SessionResume::Resumed { session, report },
                    SessionResume::Resumed {
                        session: expected,
                        report: expected_report,
                    },
                ) => {
                    assert_eq!(report, expected_report, "patch {number} at {point:?}");
                    assert_eq!(
                        snapshot_session(patched, &session).expect("saves"),
                        snapshot_session(patched, &expected).expect("saves"),
                        "patch {number} at {point:?}"
                    );
                }
                (reloaded, resumed) => {
                    assert_eq!(reloaded, resumed, "patch {number} at {point:?}");
                }
            }
        }
    }
}

#[test]
fn a_running_effect_is_not_asked_for_twice() {
    let base = compile(BASE);
    let patched = edited("    After grant.\n", "    After the map.\n");
    for rebuilt in [&base, &patched] {
        let session = drive(&base, SavePoint::PendingGrant);
        let effect = session.pending_effect().expect("pending").id.clone();
        let (mut session, _) = resumed(
            reload_session(&base, &session, rebuilt, &ResumeOptions::new()).expect("reloads"),
        );
        assert_eq!(
            next(rebuilt, &mut session, &context),
            Err(DialogueError::EffectPending {
                effect: effect.clone()
            })
        );
        acknowledge_effect(&mut session, effect, EffectAck::Completed).expect("acks");
        assert!(matches!(
            step(rebuilt, &mut session),
            DialogueEvent::Line(line) if line.id.as_str() == "l_after_grant"
        ));
    }
}

#[test]
fn a_restored_effect_still_waiting_to_be_asked_for_survives_a_reload() {
    let base = compile(BASE);
    let patched = edited("    After grant.\n", "    After the map.\n");
    let (restored, report) = resumed(resume(&base, save(&base, SavePoint::PendingGrant)));
    assert_eq!(report.level, ResumeLevel::Exact);
    let (mut session, _) = resumed(
        reload_session(&base, &restored, &patched, &ResumeOptions::new()).expect("reloads"),
    );
    assert!(matches!(
        step(&patched, &mut session),
        DialogueEvent::Effect(_)
    ));
}
