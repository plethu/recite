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
import { dialogueHandlers } from "./dialogue-calls";

await init();
const response = await fetch("/dialogue/shop.recitec");
const shop = Dialogue.fromBytes(new Uint8Array(await response.arrayBuffer()));

const session = new Session();
session.addHandlers(
  dialogueHandlers({
    conditions: {
      hasItem: ({ item }) => inventory.has(item),
    },
    effects: {
      giveItem: async ({ item }) => {
        inventory.add(item);
        await showPickup(item);
      },
    },
  }),
);
await show(session.start(shop, "", "en-GB"));

async function show(batch: OutputBatch): Promise<void> {
  for (const event of batch.events) {
    switch (event.kind) {
      case "line":
        console.log(event.speaker, event.text);
        break;
      case "prompt":
        // Pass the player's pick to session.choose(id) to continue.
        renderChoices(event.choices.filter((choice) => choice.availability.is_available));
        break;
      case "effect": {
        const next = await session.runEffect(event);
        if (next) await show(next);
        break;
      }
      case "end":
        for (const effect of event.deferred_effects) await session.runEffect(effect);
        session.end();
        break;
    }
  }
}
```

`start`, `choose` and `acknowledgeEffect` each return the events they produced, in order, stopping
when the scene waits for a choice or a blocking effect, or reaches the end. When your game's state
changes while a prompt waits, `recheckPrompt()` returns the prompt again with the choices its
conditions allow now. If a condition's handler throws, the call fails with a
`condition_evaluation_error`. Recite's errors are `Error`s named `ReciteError`, with the same `code`
the engine adapters report.

### Effects and conditions

`dialogue-calls.ts` in the example is a file Recite writes from your schema, with a type for each
effect and condition. Set the path in `recite.project.toml` and commit the file:

```toml
[bindings.typescript]
path = "src/dialogue-calls.ts"
```

`recite watch` and `recite schema bindings` update the file. `recite project validate` fails when
the file doesn't match the schema. If your code formatter changes the file, have it skip it.

Dialogue calls the handlers above as `:if has_item("lamp")` and `! blocking give_item("lamp")`.
TypeScript reports an error if a handler is missing or takes the wrong arguments. To catch scenes
compiled with a different schema, check in your tests that `session.unhandledCalls(shop)` is empty.

For a blocking effect, `runEffect` waits for the handler's promise, then continues the conversation
and returns what comes next. It doesn't wait for other effects. If an effect fails or has no
handler, Recite logs the error and the conversation continues. To do something else with these
errors, pass a function to `session.onEffectFailed`.

To handle an effect in your own code instead, write `"leave"` in place of its handler. `runEffect`
then does nothing for that effect, and you call `acknowledgeEffect` if it's blocking.

Schema enums become types such as `"calm" | "angry"`, with a constant for each value, such as
`Mood.calm`. Speakers become constants on `Speakers`. Registry IDs stay strings. If a call takes two
arguments of the same type, [name them](/reference/source-format/#naming-arguments) in dialogue so
reordering the schema can't swap them.

An effect called `give_item` in your schema is `giveItem` in TypeScript. You can choose a different
name with `code_name`:

```toml
[effects."渡す"]
code_name = "give"
modes = ["immediate"]
```

Writers use `渡す` in dialogue. Programmers use `give` in TypeScript.

`code_name` also works on enums, speakers, conditions and parameters. For the values of an enum, use
`value_code_names`:

```toml
[types."鍵"]
kind = "enum"
values = ["金", "銀"]
value_code_names = { "金" = "gold", "銀" = "silver" }
```

You can also match effects by name in the output and answer conditions with `onCondition`. Its
handler gets a list of arguments, and returns a boolean or the name of a schema enum value:

```ts
session.onCondition("has_item", (args) => inventory.has(args[0]!.value as string));
```

### Reloading a running session

When you rebuild a scene while it's playing, `reload` continues the conversation from the same line
using the new file. Pass it the new dialogue and the IDs of the lines on screen:

```ts
const { report, output } = session.reload(rebuiltShop, shownLineIds);
```

When `report.outcome` is `reloaded`, `output` has those lines and the current choices with their new
text. Use their IDs to replace the text on screen. If Recite can't find the same spot in the new
file, the outcome is `fallback` and the conversation continues with the old text. If the file hasn't
changed, the outcome is `unchanged`.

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
