# Recite runtime for JavaScript

Plays compiled [Recite](https://recite.plethu.co.uk/) dialogue (`.recitec` files) in browsers and
other JavaScript runtimes. It carries the runtime only: compile scenes with the `recite` CLI first.

```ts
import init, { Dialogue, Session } from "@plethu/recite-runtime";

await init();
const scene = Dialogue.fromBytes(
  new Uint8Array(await (await fetch("/scene.recitec")).arrayBuffer()),
);
const session = new Session();
console.log(session.start(scene, "", "").events);
```

See the [JavaScript guide](https://recite.plethu.co.uk/adapters/javascript/) for conditions,
choices, effects, translations and saves.

Licensed under MIT OR Apache-2.0.
