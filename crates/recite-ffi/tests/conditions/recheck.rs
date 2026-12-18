use super::*;

/// The game state behind the `level_ok` condition, and the buffer its value is encoded into.
struct Level {
    reached: bool,
    encoded: [u8; 32],
}

unsafe extern "C" fn level_ok(
    _query: *const ReciteConditionQuery,
    userdata: *mut std::ffi::c_void,
) -> ReciteConditionResult {
    let level = unsafe { &mut *userdata.cast::<Level>() };
    #[derive(serde::Serialize)]
    struct Encoded {
        kind: &'static str,
        value: bool,
    }
    let bytes = rmp_serde::to_vec_named(&Encoded {
        kind: "bool",
        value: level.reached,
    })
    .unwrap_or_default();
    let len = bytes.len().min(level.encoded.len());
    level.encoded[..len].copy_from_slice(&bytes[..len]);
    ReciteConditionResult {
        ok: 1,
        value_msgpack: level.encoded.as_ptr(),
        value_len: len,
        error_message: std::ptr::null(),
    }
}

fn open_available(batch: &ReciteBuffer) -> bool {
    let value = decode_batch(batch);
    let prompt = value["events"]
        .as_array()
        .expect("events")
        .iter()
        .find(|event| event["kind"] == "prompt")
        .expect("a prompt");
    prompt["choices"]
        .as_array()
        .expect("choices")
        .iter()
        .find(|choice| choice["id"] == "open")
        .expect("the `open` choice")["availability"]["is_available"]
        .as_bool()
        .expect("availability flag")
}

#[test]
fn recheck_prompt_applies_conditions_changed_after_the_prompt_arrived() {
    let bytes = compile_to_bytes(concat!(
        ":: start default\n",
        "! immediate grant_xp(50)\n",
        "> @gate\n",
        "  The door hums.\n",
        "  ? requires=(level_ok()) @open\n",
        "    Open it.\n",
        "    -> END\n",
        "  ? @leave\n",
        "    Leave.\n",
        "    -> END\n",
    ));
    let mut asset = 0;
    assert_eq!(
        unsafe { recite_asset_load(bytes.as_ptr(), bytes.len(), &raw mut asset) },
        ReciteStatus::Ok
    );
    let mut session = 0;
    assert_eq!(
        unsafe {
            recite_session_create(asset, std::ptr::null(), std::ptr::null(), &raw mut session)
        },
        ReciteStatus::Ok
    );
    let mut state = Level {
        reached: false,
        encoded: [0; 32],
    };
    // The game changes the state through the same pointer the handler reads.
    let level = &raw mut state;
    let name = cstr("level_ok");
    assert_eq!(
        unsafe {
            recite_session_register_condition(session, name.as_ptr(), Some(level_ok), level.cast())
        },
        ReciteStatus::Ok
    );

    let mut opening = ReciteBuffer::null();
    assert_eq!(
        unsafe { recite_session_begin(session, &raw mut opening) },
        ReciteStatus::Ok
    );
    assert_eq!(event_kinds(&decode_batch(&opening)), ["effect", "prompt"]);
    assert!(!open_available(&opening));

    unsafe { (*level).reached = true };
    let mut rechecked = ReciteBuffer::null();
    assert_eq!(
        unsafe { recite_session_recheck_prompt(session, &raw mut rechecked) },
        ReciteStatus::Ok
    );
    assert_eq!(event_kinds(&decode_batch(&rechecked)), ["prompt"]);
    assert!(open_available(&rechecked));

    let open = cstr("open");
    let mut chosen = ReciteBuffer::null();
    assert_eq!(
        unsafe { recite_session_choose(session, open.as_ptr(), &raw mut chosen) },
        ReciteStatus::Ok
    );

    let mut ended = ReciteBuffer::null();
    assert_eq!(
        unsafe { recite_session_recheck_prompt(session, &raw mut ended) },
        ReciteStatus::NoActiveSession,
        "the scene has ended, so there's nothing to re-check"
    );

    for mut batch in [opening, rechecked, chosen, ended] {
        unsafe { recite_buffer_free(&raw mut batch) };
    }
    recite_session_free(session);
    recite_asset_free(asset);
}
