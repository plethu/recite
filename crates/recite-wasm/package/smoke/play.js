// One playthrough every runtime smoke test runs: it crosses each boundary between JavaScript and
// the WebAssembly (bytes in and out, condition callbacks, output objects and thrown errors).

/** @param {typeof import("../dist/recite_wasm.js")} recite @param {Uint8Array} sceneBytes */
export function play({ Dialogue, Session }, sceneBytes) {
  const scene = Dialogue.fromBytes(sceneBytes);
  const session = new Session();
  session.onCondition("trusts", () => false);
  const opening = session.start(scene, "", "");
  const effect = session.choose("mkkr74x").events.find((event) => event.kind === "effect");
  const save = session.snapshot();
  const after = session.acknowledgeEffect(effect.id, undefined);
  const end = session.choose("t680psd");
  session.end();

  const restored = new Session();
  restored.onCondition("trusts", () => false);
  const resumed = restored.restore(scene, save, "exact");

  let refusal;
  try {
    new Session().start(scene, "", "");
  } catch (error) {
    refusal = { name: error.name, code: error.code };
  }
  return {
    opening: opening.events.map((event) => event.kind),
    line: opening.events[0].text,
    effect: effect.function,
    after: after.events.map((event) => event.kind),
    end: end.events.map((event) => event.kind),
    resumed: [resumed.report.outcome, resumed.output.events.map((event) => event.kind)],
    refusal,
  };
}

export const expected = {
  opening: ["line", "effect", "prompt"],
  line: "Intro line.",
  effect: "grant_item",
  after: ["prompt"],
  end: ["end"],
  resumed: ["resumed", ["effect"]],
  refusal: { name: "ReciteError", code: "missing_condition_handler_error" },
};
