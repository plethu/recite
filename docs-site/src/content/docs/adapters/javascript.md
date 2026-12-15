---
title: JavaScript
description: Play compiled Recite dialogue in a browser or JavaScript runtime.
---

`@plethu/recite-runtime` plays compiled `.recitec` files in JavaScript. It has no compiler, so
compile scenes first with `recite compile` or your project's build, then include the `.recitec`
files with your game or page. Sessions follow the
[shared adapter rules](/adapters/#shared-lifecycle-rules) and return the same output as the engine
adapters.

## Install

```sh
npm install @plethu/recite-runtime
```

Call the default export (`init`) once before anything else to load Recite's WebAssembly runtime. In
a browser, `init()` fetches the WebAssembly file itself, and bundlers such as Vite add the file to
your build.

In Node, pass the file's bytes:

```ts title="Node"
const wasm = new URL(import.meta.resolve("@plethu/recite-runtime/runtime.wasm"));
await init({ module_or_path: await readFile(wasm) });
```

In Cloudflare Workers, import the file as a module:

```ts title="Cloudflare Workers"
import wasm from "@plethu/recite-runtime/runtime.wasm";
await init({ module_or_path: wasm });
```

## Run a scene

```ts title="dialogue.ts"
import init, { Dialogue, Session, type OutputBatch } from "@plethu/recite-runtime";

await init();
const response = await fetch("/dialogue/shop.recitec");
const shop = Dialogue.fromBytes(new Uint8Array(await response.arrayBuffer()));

const session = new Session();
session.onCondition("has_item", (args) => inventory.has(args[0]!.value as string));
show(session.start(shop, "", "en-GB"));

function show(batch: OutputBatch) {
  for (const event of batch.events) {
    switch (event.kind) {
      case "line":
        console.log(event.speaker, event.text);
        break;
      case "prompt":
        // Pass the player's pick to session.choose(id) to continue.
        renderChoices(event.choices.filter((choice) => choice.availability.is_available));
        break;
      case "effect":
        if (event.mode === "blocking") {
          runEffect(event).then(() => show(session.acknowledgeEffect(event.id, undefined)));
        }
        break;
      case "end":
        session.end();
        break;
    }
  }
}
```

`start`, `choose` and `acknowledgeEffect` each return the events they produced, in order, stopping
when the scene waits for a choice or a blocking effect, or reaches the end. When your game's state
changes while a prompt waits, `recheckPrompt()` returns the prompt again with the choices its
conditions allow now. A condition handler returns a boolean or the name of a schema enum value, and
a handler that throws fails the condition. Recite's errors are `Error`s named `ReciteError`, with
the same `code` the engine adapters report.

## Translations and values

Load translators' PO files into a `Catalog` and set values for `{name}` placeholders:

```ts
const catalog = new Catalog();
catalog.addPo("fr-FR", await (await fetch("/locales/fr-FR.po")).text());
session.setCatalog(catalog);
session.setValues({ name: "Mara", count: 3 });
```

## Saves

`session.snapshot()` returns the session as bytes for your save data. Restore it with
`session.restore(dialogue, bytes, "text_edited")`. The third argument limits how far a patched
dialogue can differ from the one the save was made with. `restore` returns `{ report, output }`.
When `report.outcome` is `resumed`, show `output`. When it is `fallback`, there is no output, and
the report says where the save left off so you can choose where to restart. See
[Patching a shipped game](/guides/patching-saves/).
