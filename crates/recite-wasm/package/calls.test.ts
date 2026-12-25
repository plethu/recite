import { beforeAll, describe, expect, test } from "bun:test";
import { readFile } from "node:fs/promises";

import { dialogueHandlers, KeyKind, Mood, Speakers } from "./calls/dialogue-calls.js";
import type {
  ConditionHandlers,
  EffectHandlers,
  FeelsCondition,
  GiveItemEffect,
} from "./calls/dialogue-calls.js";
import init, {
  bindCondition,
  bindEffect,
  Dialogue,
  Session,
  type OutputBatch,
} from "./dist/index.js";

let scene: Dialogue;
/** The same scene with different text. */
let reworded: Dialogue;

beforeAll(async () => {
  await init({
    module_or_path: await readFile(new URL("./dist/recite_wasm_bg.wasm", import.meta.url)),
  });
  const load = async (name: string) =>
    Dialogue.fromBytes(await readFile(new URL(`./test-assets/${name}.recitec`, import.meta.url)));
  scene = await load("calls");
  reworded = await load("calls_reworded");
});

const conditions: ConditionHandlers = {
  atSea: () => true,
  feels: ({ mood }) => mood === Mood.wideAwake,
  moodOf: ({ who }) => (who === Speakers.ferryMan ? "calm" : "wide_awake"),
};

const effects: EffectHandlers = {
  fadeOut: () => undefined,
  giveItem: () => undefined,
  open: () => undefined,
  ring: () => undefined,
};

function playing(changes: Partial<EffectHandlers> = {}): Session {
  const session = new Session();
  session.addHandlers(dialogueHandlers({ conditions, effects: { ...effects, ...changes } }));
  return session;
}

/** Plays `batch` to the end, running each effect, and returns the lines. */
async function play(session: Session, batch: OutputBatch): Promise<string[]> {
  const lines: string[] = [];
  for (const event of batch.events) {
    if (event.kind === "line") {
      lines.push(event.text);
    }
    const requested =
      event.kind === "effect" ? [event] : event.kind === "end" ? event.deferred_effects : [];
    for (const effect of requested) {
      const next = await session.runEffect(effect);
      if (next !== undefined) {
        lines.push(...(await play(session, next)));
      }
    }
  }
  return lines;
}

/** The blocking effect that `batch` stops at. */
function waitingEffect(batch: OutputBatch) {
  const effect = batch.events.at(-1);
  if (effect?.kind !== "effect") {
    throw new Error("expected the scene to wait for an effect");
  }
  return effect;
}

describe("typed handlers", () => {
  test("read each call's arguments by name", async () => {
    const calls: unknown[] = [];
    const record = (call: unknown) => calls.push(call);
    const session = playing({ giveItem: record, open: record, ring: record });

    expect(await play(session, session.start(scene, "", ""))).toEqual(["Awake.", "Calm."]);
    expect(calls).toEqual([
      { loud: true, pitch: 1.5 },
      { key: KeyKind.gold },
      { item: "lamp", howMany: 2 },
      { loud: false, pitch: 0.5 },
    ]);
  });

  test("hold a blocking effect until its handler finishes", async () => {
    const { promise, resolve } = Promise.withResolvers<void>();
    const session = playing({ giveItem: () => promise });
    const give = waitingEffect(session.start(scene, "", ""));

    let continued = false;
    const running = session.runEffect(give).then((batch) => {
      continued = true;
      return batch;
    });
    await Promise.resolve();
    expect(continued).toBe(false);
    resolve();
    expect((await running)?.events[0]).toMatchObject({ kind: "line", text: "Awake." });
  });

  test("report a failure and continue", async () => {
    const session = playing({
      giveItem: () => Promise.reject(new Error("the bag is full")),
      ring: () => {
        throw new Error("no sound card");
      },
    });
    const failed: string[] = [];
    session.onEffectFailed((effect, error) => failed.push(`${effect.function}: ${String(error)}`));

    expect(await play(session, session.start(scene, "", ""))).toEqual(["Awake.", "Calm."]);
    expect(failed).toEqual([
      "ring: Error: no sound card",
      "give_item: Error: the bag is full",
      "ring: Error: no sound card",
    ]);
  });

  test("report an effect that has none and continue", async () => {
    const session = new Session();
    session.addHandlers({ ...dialogueHandlers({ conditions, effects }), effects: [] });
    const failed: string[] = [];
    session.onEffectFailed((effect) => failed.push(effect.function));

    expect(await play(session, session.start(scene, "", ""))).toEqual(["Awake.", "Calm."]);
    expect(failed).toEqual(["ring", "開ける", "give_item", "fade_out", "ring"]);
  });

  test("don't hold up the dialogue for an effect that isn't blocking", async () => {
    const session = playing({ ring: () => new Promise(() => undefined) });
    expect(await play(session, session.start(scene, "", ""))).toEqual(["Awake.", "Calm."]);
  });

  test("don't finish an effect of the next conversation", async () => {
    const slow = Promise.withResolvers<void>();
    const next = Promise.withResolvers<void>();
    const running = [slow.promise, next.promise];
    const session = playing({ giveItem: () => running.shift() });

    const first = session.runEffect(waitingEffect(session.start(scene, "", "")));
    session.end();
    const second = session.runEffect(waitingEffect(session.start(scene, "", "")));
    slow.resolve();
    expect(await first).toBeUndefined();
    next.resolve();
    expect((await second)?.events[0]).toMatchObject({ kind: "line", text: "Awake." });
  });

  test("finish an effect after the scene reloads", async () => {
    const giving = Promise.withResolvers<void>();
    const session = playing({ giveItem: () => giving.promise });
    const running = session.runEffect(waitingEffect(session.start(scene, "", "")));
    expect(session.reload(reworded).report.outcome).toBe("reloaded");
    giving.resolve();
    expect((await running)?.events[0]).toMatchObject({ kind: "line", text: "Wide awake." });
  });

  test("can be the methods of a class", async () => {
    class Bag implements EffectHandlers {
      readonly items: string[] = [];
      fadeOut() {}
      giveItem({ item }: GiveItemEffect) {
        this.items.push(item);
      }
      open() {}
      ring() {}
    }
    class Ferry implements ConditionHandlers {
      readonly mood: Mood = Mood.wideAwake;
      atSea() {
        return true;
      }
      feels({ mood }: FeelsCondition) {
        return mood === this.mood;
      }
      moodOf() {
        return this.mood;
      }
    }
    const bag = new Bag();
    const session = new Session();
    session.addHandlers(dialogueHandlers({ conditions: new Ferry(), effects: bag }));
    expect(await play(session, session.start(scene, "", ""))).toEqual(["Awake.", "Other."]);
    expect(bag.items).toEqual(["lamp"]);
  });

  test("leave an effect to the game's own code", async () => {
    const session = playing({ giveItem: "leave" });
    const give = waitingEffect(session.start(scene, "", ""));
    expect(await session.runEffect(give)).toBeUndefined();
    expect(session.acknowledgeEffect(give.id).events[0]).toMatchObject({ kind: "line" });
    expect(session.unhandledCalls(scene)).toEqual([]);
  });

  test("don't compile when one is missing or takes the wrong type", () => {
    const { atSea, feels } = conditions;
    const { fadeOut, open, ring } = effects;
    const refused = () => [
      // @ts-expect-error: `moodOf` has no handler.
      dialogueHandlers({ conditions: { atSea, feels }, effects }),
      // @ts-expect-error: `giveItem` has no handler.
      dialogueHandlers({ conditions, effects: { fadeOut, open, ring } }),
      // @ts-expect-error: `howMany` is a number.
      dialogueHandlers({ conditions, effects: { ...effects, giveItem: takesText } }),
      // @ts-expect-error: `sleepy` isn't a mood.
      dialogueHandlers({ conditions: { ...conditions, moodOf: () => "sleepy" }, effects }),
    ];
    const takesText = (call: { howMany: string }) => call.howMany.trim();
    expect(refused).toBeFunction();
  });
});

describe("unhandled calls", () => {
  test("are listed once each", () => {
    const session = new Session();
    expect(session.unhandledCalls(scene)).toEqual([
      "effect `ring` has no handler",
      "effect `開ける` has no handler",
      "effect `give_item` has no handler",
      "effect `fade_out` has no handler",
      "condition `at_sea` has no handler",
      "condition `feels` has no handler",
      "condition `mood_of` has no handler",
    ]);
    session.onCondition("feels", () => true);
    expect(session.unhandledCalls(scene)).not.toContain("condition `feels` has no handler");
    expect(playing().unhandledCalls(scene)).toEqual([]);
  });

  test("include arguments that don't fit", () => {
    const session = playing();
    session.addHandlers({
      conditions: [
        bindCondition({
          name: "feels",
          count: 1,
          read: (args) => args.int(0),
          handler: () => true,
          owner: {},
        }),
      ],
      effects: [
        bindEffect({
          name: "give_item",
          count: 1,
          read: (args) => args.string(0),
          handler: () => undefined,
          owner: {},
        }),
      ],
    });
    expect(session.unhandledCalls(scene)).toEqual([
      "effect `give_item` doesn't match its type: expected 1 arguments, found 2",
      "condition `feels` doesn't match its type: argument 1 isn't a value of type `int`",
    ]);
  });
});
