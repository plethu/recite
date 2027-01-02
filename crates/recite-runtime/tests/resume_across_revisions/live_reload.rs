//! Running sessions moved onto patched revisions without going through a save.

use recite_core::compiled::{DialogueRef, FlatDialogue, encode_compiled_dialogue};
use recite_runtime::{
    DialogueError, DialogueEvent, EffectAck, acknowledge_effect, next,
    resume::{ResumeLevel, ResumeOptions, SessionResume, reload_session, resume_session},
    snapshot::{decode_session_messagepack, encode_session_messagepack, snapshot_session},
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

#[test]
fn flat_sessions_preserve_wire_anchors_and_continuations() {
    let owned = compile(BASE);
    let bytes = encode_compiled_dialogue(&owned).unwrap();
    let flat = FlatDialogue::read(&bytes).unwrap();
    for point in ALL_POINTS {
        let owned_session = drive(&owned, point);
        let flat_session = drive(&flat, point);
        assert_eq!(flat_session, owned_session, "{point:?}");
        let owned_save = encode_session_messagepack(&owned, &owned_session).unwrap();
        assert_eq!(
            encode_session_messagepack(&flat, &flat_session).unwrap(),
            owned_save,
            "{point:?}"
        );

        let mut restored_owned = decode_session_messagepack(&owned, &owned_save).unwrap();
        let mut restored_flat = decode_session_messagepack(&flat, &owned_save).unwrap();
        assert_eq!(restored_flat, restored_owned, "{point:?}");
        assert_eq!(
            play_out(&flat, &mut restored_flat),
            play_out(&owned, &mut restored_owned)
        );
    }
}

#[test]
fn mixed_reload_matches_owned_with_pending_state_and_removed_blocks() {
    let base = compile(BASE);
    let base_bytes = encode_compiled_dialogue(&base).unwrap();
    let flat_base = FlatDialogue::read(&base_bytes).unwrap();
    let edited = edited("    After grant.\n", "    After the map.\n");
    let removed = compile(":: replaced default\n> @l_replaced\n  Replaced.\n-> END\n");
    let options = ResumeOptions::new();
    for rebuilt in [&base, &edited, &removed] {
        let rebuilt_bytes = encode_compiled_dialogue(rebuilt).unwrap();
        let flat_rebuilt = FlatDialogue::read(&rebuilt_bytes).unwrap();
        for point in [
            SavePoint::PendingPrompt,
            SavePoint::PendingGrant,
            SavePoint::InsideMatch,
        ] {
            let session = drive(&flat_base, point);
            let before = session.clone();
            let expected = reload_session(&base, &session, rebuilt, &options).unwrap();
            for (current, target) in [
                (DialogueRef::from(&base), DialogueRef::from(&flat_rebuilt)),
                (DialogueRef::from(&flat_base), DialogueRef::from(rebuilt)),
                (
                    DialogueRef::from(&flat_base),
                    DialogueRef::from(&flat_rebuilt),
                ),
            ] {
                assert_eq!(
                    reload_session(current, &session, target, &options).unwrap(),
                    expected
                );
            }
            assert_eq!(session, before);
        }
    }
}

#[test]
fn mixed_reload_rejects_a_different_asset_without_disturbing_the_pending_effect() {
    use recite_core::compiled::{CompiledAssetId, CompiledDialogue};

    let base = compile(BASE);
    let mut changed = base.clone().into_payload();
    changed.header.asset_id = CompiledAssetId::new("other.recitec").unwrap();
    let other = CompiledDialogue::new(changed);
    let base_bytes = encode_compiled_dialogue(&base).unwrap();
    let other_bytes = encode_compiled_dialogue(&other).unwrap();
    let flat_base = FlatDialogue::read(&base_bytes).unwrap();
    let flat_other = FlatDialogue::read(&other_bytes).unwrap();
    let session = drive(&base, SavePoint::PendingGrant);
    let before = session.clone();
    let options = ResumeOptions::new();
    let expected = reload_session(&base, &session, &other, &options).unwrap_err();
    for (current, target) in [
        (DialogueRef::from(&base), DialogueRef::from(&flat_other)),
        (DialogueRef::from(&flat_base), DialogueRef::from(&other)),
        (
            DialogueRef::from(&flat_base),
            DialogueRef::from(&flat_other),
        ),
    ] {
        assert_eq!(
            reload_session(current, &session, target, &options).unwrap_err(),
            expected
        );
        assert_eq!(session, before);
    }
}
