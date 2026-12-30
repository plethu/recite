import { beforeAll, describe, expect, test } from "bun:test";
import { readFile } from "node:fs/promises";

import init, {
  Catalog,
  Dialogue,
  Session,
  type OutputBatch,
  type OutputEvent,
} from "./dist/index.js";

const assets = new URL("./test-assets/", import.meta.url);
const scenarios = new URL(
  "../../../fixtures/adapter-conformance/v1/scenarios.json",
  import.meta.url,
);

async function dialogue(name: string): Promise<Dialogue> {
  return Dialogue.fromBytes(await readFile(new URL(`${name}.recitec`, assets)));
}

function kinds(batch: OutputBatch): string[] {
  return batch.events.map((event) => event.kind);
}

function only<K extends OutputEvent["kind"]>(
  batch: OutputBatch,
  kind: K,
): Extract<OutputEvent, { kind: K }> {
  const events = batch.events.filter(
    (event): event is Extract<OutputEvent, { kind: K }> => event.kind === kind,
  );
  expect(events).toHaveLength(1);
  return events[0]!;
}

function reciteError(action: () => unknown): { code: string; message: string } {
  try {
    action();
  } catch (error) {
    expect(error).toBeInstanceOf(Error);
    expect((error as Error).name).toBe("ReciteError");
    return error as { code: string; message: string };
  }
  throw new Error("expected a ReciteError");
}

function trusting(session: Session, trusts: boolean): Session {
  session.onCondition("trusts", (args) => {
    expect(args).toEqual([{ kind: "identifier", value: "player" }]);
    return trusts;
  });
  return session;
}

let runtimeSurface: Dialogue;

beforeAll(async () => {
  await init({
    module_or_path: await readFile(new URL("./dist/recite_wasm_bg.wasm", import.meta.url)),
  });
  runtimeSurface = await dialogue("runtime_surface");
});

describe("a session", () => {
  test("plays a scene through choices, effects and its end", async () => {
    const scene = await dialogue("runtime_surface");
    const session = trusting(new Session(), false);

    const opening = session.start(scene, "", "");
    expect(opening.batch_format_version).toBe(0);
    expect(kinds(opening)).toEqual(["line", "effect", "prompt"]);
    expect(only(opening, "line")).toMatchObject({
      id: "ndccqx1",
      text: "Intro line.",
      speaker: null,
    });
    expect(only(opening, "effect")).toMatchObject({
      mode: "immediate",
      function: "intro_sfx",
      args: [],
    });
    const prompt = only(opening, "prompt");
    expect(prompt.choices.map((choice) => [choice.id, choice.availability.is_available])).toEqual([
      ["mkkr74x", true],
      ["j12cqy0", false],
    ]);
    expect(prompt.choices[1]!.availability.reason_tree).not.toBeNull();

    const work = session.choose("mkkr74x");
    const grant = only(work, "effect");
    expect(grant).toMatchObject({
      mode: "blocking",
      function: "grant_item",
      args: [{ kind: "identifier", value: "map" }],
    });

    const after = session.acknowledgeEffect(grant.id, undefined);
    expect(only(after, "prompt").choices.map((choice) => choice.id)).toEqual(["t680psd"]);

    const end = only(session.choose("t680psd"), "end");
    expect(end.deferred_effects.map((effect) => effect.function)).toEqual(["finished_work"]);

    // As in every engine adapter, the game ends the session; until then it can't start another.
    expect(reciteError(() => session.start(scene, "", "")).code).toBe(
      "session_already_active_error",
    );
    session.end();
    expect(session.active).toBe(false);
    expect(kinds(session.start(scene, "", ""))).toEqual(["line", "effect", "prompt"]);
  });

  test("refuses a choice the prompt doesn't offer and keeps waiting", async () => {
    const session = trusting(new Session(), false);
    session.start(await dialogue("runtime_surface"), "", "");
    expect(reciteError(() => session.choose("j12cqy0")).code).toBe("unavailable_choice_error");
    expect(session.active).toBe(true);
    expect(kinds(session.choose("mkkr74x"))).toEqual(["effect"]);
  });

  test("re-checks a waiting prompt after the game's state changes", async () => {
    let trusts = false;
    const session = new Session();
    session.onCondition("trusts", () => trusts);
    const locked = (batch: OutputBatch) =>
      only(batch, "prompt").choices.find((choice) => choice.id === "j12cqy0")!.availability
        .is_available;

    expect(locked(session.start(await dialogue("runtime_surface"), "", ""))).toBe(false);
    trusts = true;
    const rechecked = session.recheckPrompt();

    expect(kinds(rechecked)).toEqual(["prompt"]);
    expect(locked(rechecked)).toBe(true);
    expect(kinds(session.choose("j12cqy0"))).toEqual(["line", "end"]);
  });

  test("reports a condition with no handler and starts nothing", () => {
    const session = new Session();
    expect(reciteError(() => session.start(runtimeSurface, "", "")).code).toBe(
      "missing_condition_handler_error",
    );
    expect(session.active).toBe(false);
  });

  test("fails a condition whose handler throws, with the thrown message", () => {
    const session = new Session();
    session.onCondition("trusts", () => {
      throw new Error("the save has no trust table");
    });
    const error = reciteError(() => session.start(runtimeSurface, "", ""));
    expect(error.code).toBe("condition_evaluation_error");
    expect(error.message).toContain("the save has no trust table");
  });

  test("rejects a condition result that is neither a boolean nor a variant name", () => {
    const session = new Session();
    session.onCondition("trusts", () => 1 as unknown as boolean);
    expect(reciteError(() => session.start(runtimeSurface, "", "")).code).toBe(
      "invalid_condition_result_error",
    );
  });
});

describe("saves", () => {
  test("resume on a patched dialogue up to the level the game allows", async () => {
    const original = await dialogue("runtime_surface");
    // The patch rewords the opening line, so the opening block is text-edited and `work` is not.
    const patched = await dialogue("runtime_surface_text_edited");
    const playing = trusting(new Session(), true);
    playing.start(original, "", "");
    const atPrompt = playing.snapshot();
    expect(atPrompt).toBeInstanceOf(Uint8Array);
    playing.choose("mkkr74x");
    const atEffect = playing.snapshot();

    const reworded = trusting(new Session(), true).restore(patched, atPrompt, "text_edited");
    expect(reworded.report).toMatchObject({
      outcome: "resumed",
      level: "text_edited",
      block_id: "start",
      prompt: "kept",
    });
    expect(reworded.output?.events.map((event) => event.kind)).toEqual(["prompt"]);

    const refused = trusting(new Session(), true).restore(patched, atPrompt, "unchanged_block");
    expect(refused.report).toMatchObject({ outcome: "fallback", required_level: "text_edited" });
    expect(refused.output).toBeUndefined();

    const untouched = trusting(new Session(), true).restore(patched, atEffect, "unchanged_block");
    expect(untouched.report).toMatchObject({
      outcome: "resumed",
      level: "unchanged_block",
      block_id: "work",
    });
    expect(untouched.output?.events.map((event) => event.kind)).toEqual(["effect"]);

    const exact = trusting(new Session(), true).restore(patched, atEffect, "exact");
    expect(exact.report.outcome).toBe("fallback");
    if (exact.report.outcome === "fallback") {
      expect(exact.report.pending_effect?.function).toBe("grant_item");
    }
  });

  test("refuse an unknown resume level", () => {
    const session = new Session();
    const error = reciteError(() =>
      session.restore(runtimeSurface, new Uint8Array(), "close_enough" as "exact"),
    );
    expect(error.code).toBe("validation_error");
  });
});

describe("reloading", () => {
  test("continues from the same line with the new text", async () => {
    const session = trusting(new Session(), true);
    const opening = session.start(await dialogue("runtime_surface"), "", "");
    const patched = await dialogue("runtime_surface_text_edited");

    const reloaded = session.reload(patched, [only(opening, "line").id]);
    expect(reloaded.report).toMatchObject({ outcome: "reloaded", block_id: "start" });
    const shown = reloaded.output!;
    expect(kinds(shown)).toEqual(["line", "prompt"]);
    expect(only(shown, "line").id).toBe(only(opening, "line").id);
    expect(only(shown, "line").text).not.toBe(only(opening, "line").text);
    expect(kinds(session.choose("mkkr74x"))).toEqual(["effect"]);

    expect(session.reload(patched)).toMatchObject({ report: { outcome: "unchanged" } });
  });

  test("keeps playing the old scene when the new one has lost its place", async () => {
    const session = trusting(new Session(), true);
    session.start(await dialogue("runtime_surface"), "", "");
    const { report, output } = session.reload(await dialogue("runtime_surface_changed"));
    expect(report.outcome).toBe("fallback");
    expect(output).toBeUndefined();
    expect(kinds(session.choose("mkkr74x"))).toEqual(["effect"]);
  });
});

describe("adapter conformance", async () => {
  const manifest = JSON.parse(await readFile(scenarios, "utf8")) as {
    scenarios: Array<{
      id: string;
      execution_mode: string;
      steps: Array<{ expect: Record<string, unknown> }>;
    }>;
  };
  const scenario = (id: string) => manifest.scenarios.find((candidate) => candidate.id === id)!;

  test("preserves multilingual names and values during playback", async () => {
    const session = new Session();
    let evaluated = false;
    session.onCondition("鍵がある", (args) => {
      expect(args).toEqual([{ kind: "identifier", value: "金" }]);
      evaluated = true;
      return true;
    });
    session.setValues({ "نام\u200cکاربر": "لیلا" });

    const opening = session.start(await dialogue("multilingual_scene"), "", "");
    expect(evaluated).toBe(true);
    expect(kinds(opening)).toEqual(["prompt"]);
    const prompt = only(opening, "prompt");
    expect(prompt.line).toBeNull();
    expect(prompt.choices).toHaveLength(1);
    expect(prompt.choices[0]).toMatchObject({
      id: "open_door",
      text: "Open the door.",
      availability: { is_available: true },
    });

    const selected = session.choose("open_door");
    expect(kinds(selected)).toEqual(["effect", "line", "end"]);
    const effect = only(selected, "effect");
    expect(effect.mode).toBe("immediate");
    expect(effect.function).toBe("افتح");
    expect(effect.args).toEqual([
      { kind: "identifier", value: "синий" },
      { kind: "integer", value: 2 },
    ]);
    const line = only(selected, "line");
    expect(line).toMatchObject({
      id: "door_open",
      source_text: "[強調]Bonjour, {نام\u200cکاربر}![/強調]",
      text: "[強調]Bonjour, لیلا![/強調]",
      speaker: "दीपा",
    });
    expect(line.metadata).toEqual([{ key: "tonalité", value: { kind: "string", value: "calme" } }]);
    expect(only(selected, "end").deferred_effects).toEqual([]);
  });

  test("plural_line_structured_metadata_adapter_runner_required", async () => {
    const expected = scenario("plural_line_structured_metadata_adapter_runner_required");
    expect(expected.execution_mode).toBe("adapter_runner_required");
    const catalog = new Catalog();
    catalog.addPo(
      "fr-FR",
      [
        'msgid ""',
        'msgstr ""',
        '"Plural-Forms: nplurals=2; plural=(n != 1);\\n"',
        "",
        'msgctxt "plural_line"',
        'msgid "You have one letter."',
        'msgid_plural "You have {count} letters."',
        'msgstr[0] "Vous avez une lettre."',
        'msgstr[1] "Vous avez {count} lettres."',
        "",
      ].join("\n"),
    );
    const session = new Session();
    session.setCatalog(catalog);
    session.setValues({ count: 2 });
    const line = only(session.start(await dialogue("plural_runtime"), "", "fr-FR"), "line");
    expect(line.text).toBe("Vous avez 2 lettres.");
    expect(line.plural).toEqual(
      expected.steps[2]!.expect["line_plural"] as NonNullable<typeof line.plural>,
    );
  });

  test("localisation_error_adapter_runner_required", () => {
    expect(scenario("localisation_error_adapter_runner_required").execution_mode).toBe(
      "adapter_runner_required",
    );
    const catalog = new Catalog();
    expect(
      reciteError(() => catalog.addPo("fr-FR", 'msgctxt "ndccqx1"\nmsgid "Intro line."\nmsgstr'))
        .code,
    ).toBe("localisation_error");
    expect(reciteError(() => catalog.addPo("not a locale", "")).code).toBe("localisation_error");
  });
});

describe("interpolation values", () => {
  test("refuse values a placeholder can't show", () => {
    const session = new Session();
    expect(reciteError(() => session.setValues({ count: Number.NaN })).code).toBe(
      "validation_error",
    );
    expect(reciteError(() => session.setValues({ count: {} as unknown as string })).code).toBe(
      "validation_error",
    );
    session.setValues({ name: "Mara", count: 3, ratio: 0.5, big: 2n, ready: true });
  });
});
