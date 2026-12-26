import { beforeAll, expect, spyOn, test } from "bun:test";
import { readFile } from "node:fs/promises";

import init, { Dialogue, Session, type OutputBatch } from "./dist/index.js";
import { DialogueState } from "./test-assets/market/game/dialogue-state.js";
import { giveItemHandler } from "./test-assets/market/game/handlers/give-item-handler.js";
import { hasItemHandler } from "./test-assets/market/game/handlers/has-item-handler.js";
import { tideHandler } from "./test-assets/market/game/handlers/tide-handler.js";

beforeAll(async () => {
  await init({
    module_or_path: await readFile(new URL("./dist/recite_wasm_bg.wasm", import.meta.url)),
  });
});

test("the code an import writes plays the dialogue and remembers its variables", async () => {
  const scene = new URL("./test-assets/market/build/main.recitec", import.meta.url);
  const market = Dialogue.fromBytes(await readFile(scene));
  const warnings = spyOn(console, "warn").mockImplementation(() => undefined);
  const session = new Session();
  const state = new DialogueState();
  state.attach(session, {
    conditions: { ...hasItemHandler(), ...tideHandler() },
    effects: { ...giveItemHandler() },
  });
  expect(session.unhandledCalls(market)).toEqual([]);

  const heard: string[] = [];
  const picks = ["Buy a loaf", "Leave"];
  const play = async (batch: OutputBatch): Promise<void> => {
    for (const event of batch.events) {
      if (event.kind === "line") {
        heard.push(event.text);
      } else if (event.kind === "effect") {
        const next = await session.runEffect(event);
        if (next) {
          await play(next);
        }
      } else if (event.kind === "prompt") {
        const pick = picks.shift();
        const choice = event.choices.find(({ text }) => text === pick);
        expect(choice?.availability.is_available).toBe(true);
        await play(session.choose(choice!.id));
      }
    }
  };
  await play(session.start(market, "", ""));
  const warned = warnings.mock.calls.map(([text]) => String(text));
  warnings.mockRestore();

  expect(heard).toEqual([
    "Hello, Ada. That's 0.5 each.",
    "Mind the water.",
    "You have 2 coins left.",
    "Another?",
    "Back again, Ada? You have 2 coins.",
    "Mind the water.",
  ]);
  expect(state.gold).toBe(2);
  expect(state.met).toBe(true);
  expect(new Set(warned)).toEqual(
    new Set([
      "tideHandler isn't written yet",
      "hasItemHandler isn't written yet",
      "giveItemHandler isn't written yet",
    ]),
  );
});
