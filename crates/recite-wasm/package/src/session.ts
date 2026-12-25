import type { EffectBinding, Handlers } from "./calls.js";
import {
  Session as RuntimeSession,
  type ConditionHandler,
  type Dialogue,
  type DialogueCall,
  type Effect,
  type OutputBatch,
  type TaggedValue,
} from "./recite_wasm.js";

type Check = (args: readonly TaggedValue[]) => void;

/** Hears about an effect that has no handler, or whose handler failed. */
export type EffectFailureHandler = (effect: Effect, error: unknown) => void;

const acceptAnything: Check = () => undefined;

/**
 * One playthrough of a dialogue. Each call returns the events it produced, in order, until the
 * dialogue waits for a choice, an acknowledged effect or the end.
 */
export class Session extends RuntimeSession {
  readonly #conditions = new Map<string, Check>();
  readonly #effects = new Map<string, EffectBinding>();
  #reportFailure: EffectFailureHandler = (effect, error) => {
    console.error(`effect \`${effect.function}\` failed:`, error);
  };
  /** Counts conversations, because the next one can ask for an effect with the same ID. */
  #conversation = 0;

  /** Answers conditions and runs effects with the handlers from the game's generated bindings. */
  addHandlers({ conditions, effects }: Handlers): void {
    for (const { name, answer, check } of conditions) {
      super.onCondition(name, answer);
      this.#conditions.set(name, check);
    }
    for (const effect of effects) {
      this.#effects.set(effect.name, effect);
    }
  }

  /** Answers the condition `name` with `handler`, replacing any earlier handler for it. */
  override onCondition(name: string, handler: ConditionHandler): void {
    super.onCondition(name, handler);
    this.#conditions.set(name, acceptAnything);
  }

  /** Tells `handler` about effects that fail, instead of logging them to the console. */
  onEffectFailed(handler: EffectFailureHandler): void {
    this.#reportFailure = handler;
  }

  /**
   * Runs `effect` with its handler. For a blocking effect, waits for the handler to finish, then
   * continues the dialogue and returns what follows. Doesn't wait for other effects, and returns
   * nothing for them, for an effect left to the game's own code, or when the conversation ended
   * while the handler ran.
   *
   * When the handler fails, `onEffectFailed` hears about it and the dialogue continues.
   */
  async runEffect(effect: Effect): Promise<OutputBatch | undefined> {
    const binding = this.#effects.get(effect.function);
    if (binding !== undefined && binding.run === undefined) {
      return undefined;
    }
    const conversation = this.#conversation;
    const finished = this.#finish(effect, binding);
    if (effect.mode !== "blocking") {
      return undefined;
    }
    const failure = await finished;
    return conversation === this.#conversation
      ? this.acknowledgeEffect(effect.id, failure)
      : undefined;
  }

  /** Runs the handler and returns why it failed, if it did. */
  async #finish(effect: Effect, binding: EffectBinding | undefined): Promise<string | undefined> {
    try {
      if (binding?.run === undefined) {
        throw new Error("it has no handler");
      }
      await binding.run(effect.args);
      return undefined;
    } catch (error) {
      this.#reportFailure(effect, error);
      return message(error);
    }
  }

  /** Ends the playthrough, so the session can start another. */
  override end(): void {
    super.end();
    this.#conversation += 1;
  }

  /**
   * The effects and conditions `dialogue` uses that have no handler, or that pass arguments the
   * handler doesn't take. A test can check that this is empty.
   */
  unhandledCalls(dialogue: Dialogue): string[] {
    const { conditions, effects } = dialogue.calls();
    const problems = [
      ...effects.map((call) => problem("effect", call, this.#effects.get(call.function)?.check)),
      ...conditions.map((call) => problem("condition", call, this.#conditions.get(call.function))),
    ];
    return [...new Set(problems.filter((found) => found !== undefined))];
  }
}

function problem(kind: string, call: DialogueCall, check: Check | undefined): string | undefined {
  const name = `${kind} \`${call.function}\``;
  if (check === undefined) {
    return `${name} has no handler`;
  }
  try {
    check(call.args);
    return undefined;
  } catch (error) {
    return `${name} doesn't match its type: ${message(error)}`;
  }
}

function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
