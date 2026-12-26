import { expect, test } from "bun:test";
import { readFile } from "node:fs/promises";

import { Compiler, CompilerOptions, JsonFileHandler } from "inkjs/full";

import {
  bindDialogue,
  setDialogueValues,
  Tide,
  type ConditionHandlers,
  type EffectHandlers,
} from "./test-assets/harbour/game/dialogue-bindings.js";
import { giveHandler } from "./test-assets/harbour/game/handlers/give-handler.js";

class Inventory {
  readonly items = new Map<string, number>();

  /** One object can handle several calls. */
  readonly effects: Pick<EffectHandlers, "give"> = {
    give: ({ item, count }) => {
      this.items.set(item, (this.items.get(item) ?? 0) + count);
    },
  };

  readonly conditions: Pick<ConditionHandlers, "hasItem"> = {
    hasItem: ({ item }) => this.items.has(item),
  };
}

const sea: Pick<ConditionHandlers, "tide" | "deeper"> = {
  tide: () => Tide.low,
  deeper: ({ than }) => than > 10,
};

async function harbour() {
  const folder = new URL("./test-assets/harbour/", import.meta.url);
  const paths = ["main.ink", "ferry.ink", "harbour.ink", "signals.ink", "town/market.ink"];
  const files = Object.fromEntries(
    await Promise.all(
      paths.map(async (path) => [path, await readFile(new URL(path, folder), "utf8")] as const),
    ),
  );
  const options = new CompilerOptions("main.ink", [], false, null, new JsonFileHandler(files));
  return new Compiler(files["main.ink"]!, options).Compile();
}

test("the code an export writes connects a game's handlers to inkjs", async () => {
  const story = await harbour();
  const inventory = new Inventory();
  const heard: string[] = [];
  bindDialogue(story, {
    effects: {
      ...inventory.effects,
      stop: ({ note }) => {
        heard.push(`stopped: ${note}`);
      },
    },
    conditions: {
      ...inventory.conditions,
      ...sea,
      wanted: () => true,
      visited: ({ place }) => {
        heard.push(`asked about ${place}`);
        return false;
      },
    },
  });
  setDialogueValues(story, { berthOpen: true, cratesLeft: 3, playerName: "Ada" });

  for (const knot of ["quay", "Variables"]) {
    story.ChoosePathString(knot);
    while (story.canContinue) {
      heard.push(story.Continue()!.trimEnd());
    }
    heard.push(...story.currentChoices.map(({ text }) => `> ${text}`));
  }

  expect(heard).toEqual([
    "[slow]Morning[/slow], Ada. [pause]Mind the ropes: they're wet.",
    "3 crates left.",
    "Too shallow [again] #1 // not today.",
    'asked about the "Gull"',
    "",
    "> Wait.",
    "Wait[pause] for it, [pulse=big_slow width=5px]now[/pulse]: true, not {0}.",
    "Look in C:\\: it's not on [slow]the chart[/slow].",
    "3 slips in C:\\",
    'asked about the "Gull"',
    "asked about c:\\x",
    'stopped: say "all > hands" {now} in c:\\d',
    "",
  ]);
  expect(inventory.items).toEqual(new Map([["lantern", 2]]));
});

test("a handler that isn't written yet says which it is", () => {
  expect(() => giveHandler().give({ item: "lantern", count: 1 })).toThrow("giveHandler");
});
