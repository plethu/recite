---
title: C
description: Play compiled Recite dialogue from any engine or language that can call C.
---

Use the C API to play `.recitec` files from an engine or language without its own adapter, such as
Unreal. The Unity adapter is built on it. Sessions follow the
[shared adapter rules](/adapters/#shared-lifecycle-rules).

## Build the library

Releases don't include the library on its own yet, so build it from a Recite checkout:

```sh
cargo build --release -p recite-ffi
```

Link your game with the shared or static `recite_ffi` library in `target/release`, and include
[`include/recite.h`](https://github.com/plethu/recite/blob/main/include/recite.h) from the same
checkout. The API can change between minor versions before 1.0, so update the library and header
together.

## Run a scene

```c title="dialogue.c"
#include "recite.h"
#include <stdio.h>

void show(const uint8_t *messagepack, size_t len);

static ReciteConditionResult has_key(const ReciteConditionQuery *query,
                                     void *game) {
    // {"kind": "bool", "value": true}
    static const uint8_t yes[] = "\x82\xa4kind\xa4" "bool" "\xa5value\xc3";
    return (ReciteConditionResult){
        .ok = 1, .value_msgpack = yes, .value_len = sizeof yes - 1};
}

static int check(ReciteStatus status) {
    if (status == RECITE_STATUS_OK) return 1;
    fprintf(stderr, "%s\n", recite_last_error_message());
    return 0;
}

void play(const uint8_t *recitec, size_t len, void *game) {
    uint64_t asset = 0, session = 0;
    ReciteBuffer batch = {0};

    if (check(recite_asset_load(recitec, len, &asset)) &&
        check(recite_session_create(asset, "shop", NULL, &session)) &&
        check(recite_session_register_condition(
            session, "has_key", has_key, game)) &&
        check(recite_session_begin(session, &batch))) {
        show(batch.data, batch.len); // Decode the lines, choices and effects.
        recite_buffer_free(&batch);
    }
    recite_session_free(session);
    recite_asset_free(asset);
}
```

Each call that moves the scene on writes one batch of lines, choices and effects, encoded as
[MessagePack](https://msgpack.org/). Continue with `recite_session_choose` or
`recite_session_acknowledge_effect`.

- Free every `ReciteBuffer` with `recite_buffer_free`, using the same copy of the library.
- Use a session from one thread, and don't call Recite from inside a condition callback.
- Copy the text from `recite_last_error_message` before you call Recite again.

`recite_session_snapshot` returns bytes for your save data, and `recite_session_prepare_resume`
restores them, even into a patched scene. See [Patching a shipped game](/guides/patching-saves/).

To test edits without restarting a conversation, load the rebuilt asset and call
`recite_session_reload`. The session continues from the same line using the new asset, and you get
back the current lines and choices to redraw.

The header documents each function. The
[C ABI design](https://github.com/plethu/recite/blob/main/docs/c-abi-boundary-design.md) covers the
MessagePack payloads, translations and error codes.
