---
title: JavaScript
description: Play compiled dialogue in a browser, Electron, Tauri or any JavaScript runtime.
---

The `@plethu/recite-runtime` package plays compiled `.recitec` files in JavaScript. It carries only
the runtime, not the compiler: build your scenes with `recite compile` or your project's build, then
ship the `.recitec` files with your game or page. It follows the same session rules as the engine
adapters and returns the same output.

## Install

```sh
npm install @plethu/recite-runtime
```

The package is an ES module with its WebAssembly beside it. Call its default export once before
anything else. In a browser it fetches the WebAssembly itself, and bundlers such as Vite find it on
their own. Node can't fetch local files, so pass the bytes; Cloudflare Workers can't compile
WebAssembly at run time, so import it as a module:

```ts title="Node"
const wasm = new URL(import.meta.resolve("@plethu/recite-runtime/runtime.wasm"));
await init({ module_or_path: await readFile(wasm) });
```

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

Each call returns the events it produced, in order, until the scene waits for a choice, a blocking
effect or the end. Conditions are functions that return a boolean, or the name of a schema enum
value; throw to fail one. Failures are `Error`s named `ReciteError`, with the same `code` the engine
adapters report.

## Translations and values

Load translators' PO files into a `Catalog`, and give `{name}` placeholders their values:

```ts
const catalog = new Catalog();
catalog.addPo("fr-FR", await (await fetch("/locales/fr-FR.po")).text());
session.setCatalog(catalog);
session.setValues({ name: "Mara", count: 3 });
```

## Saves

`session.snapshot()` returns the session as bytes to store beside your own save. Restore it with
`session.restore(dialogue, bytes, "text_edited")`, naming how far a patched dialogue may differ from
the one the save was made with. The result's `report.outcome` is `resumed`, with the output to show,
or `fallback`, with where the save left off so you can restart sensibly. See
[Patching a shipped game](/guides/patching-saves/).
