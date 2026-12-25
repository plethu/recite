import type { TaggedValue } from "./recite_wasm.js";

/** The arguments of an effect or condition, read as the types its schema gives them. */
export class Arguments {
  readonly #values: readonly TaggedValue[];

  constructor(values: readonly TaggedValue[], count: number) {
    if (values.length !== count) {
      throw new Error(`expected ${count} arguments, found ${values.length}`);
    }
    this.#values = values;
  }

  string(index: number): string {
    const value = this.#values[index];
    if (value?.kind === "string" || value?.kind === "identifier") {
      return value.value;
    }
    throw mismatch(index, "string");
  }

  int(index: number): number {
    const value = this.#values[index];
    if (value?.kind === "integer") {
      return value.value;
    }
    throw mismatch(index, "int");
  }

  float(index: number): number {
    const value = this.#values[index];
    if (value?.kind === "float") {
      return value.value;
    }
    throw mismatch(index, "float");
  }

  bool(index: number): boolean {
    const value = this.#values[index];
    if (value?.kind === "boolean") {
      return value.value;
    }
    throw mismatch(index, "bool");
  }

  oneOf<Values extends Readonly<Record<string, string>>>(
    index: number,
    values: Values,
  ): Values[keyof Values] {
    const found = this.string(index);
    for (const value of Object.values(values) as Array<Values[keyof Values]>) {
      if (value === found) {
        return value;
      }
    }
    throw new Error(`argument ${index + 1} is \`${found}\`, which its type doesn't have`);
  }
}

function mismatch(index: number, expected: string): Error {
  return new Error(`argument ${index + 1} isn't a value of type \`${expected}\``);
}

/**
 * Runs an effect. A blocking effect finishes when the function returns or its promise resolves.
 * `"leave"` leaves the effect to the game's own code.
 */
export type EffectHandler<Call = void> = ((call: Call) => unknown) | "leave";

interface Binding {
  readonly name: string;
  /** Throws when the arguments don't fit the call's type. */
  readonly check: (args: readonly TaggedValue[]) => void;
}

export interface ConditionBinding extends Binding {
  readonly answer: (args: readonly TaggedValue[]) => boolean | string;
}

export interface EffectBinding extends Binding {
  /** Absent when the game's own code handles the effect. */
  readonly run?: (args: readonly TaggedValue[]) => unknown;
}

/** A game's handlers, as the `dialogueHandlers` that `recite schema bindings` writes returns them. */
export interface Handlers {
  readonly conditions: readonly ConditionBinding[];
  readonly effects: readonly EffectBinding[];
}

/** How to read one effect or condition, and the game's handler for it. */
interface Bound<Call, Handler> {
  /** Its name in dialogue. */
  readonly name: string;
  /** How many arguments it takes. */
  readonly count: number;
  readonly read: (args: Arguments) => Call;
  readonly handler: Handler;
  /** The object the handler came from, so a class's methods can use `this`. */
  readonly owner: object;
}

/** Used by the file `recite schema bindings` writes. */
export function bindCondition<Call>({
  name,
  count,
  read,
  handler,
  owner,
}: Bound<Call, (call: Call) => boolean | string>): ConditionBinding {
  const parse = (args: readonly TaggedValue[]) => read(new Arguments(args, count));
  return { name, check: parse, answer: (args) => handler.call(owner, parse(args)) };
}

/** Used by the file `recite schema bindings` writes. */
export function bindEffect<Call>({
  name,
  count,
  read,
  handler,
  owner,
}: Bound<Call, EffectHandler<Call>>): EffectBinding {
  const parse = (args: readonly TaggedValue[]) => read(new Arguments(args, count));
  return handler === "leave"
    ? { name, check: parse }
    : { name, check: parse, run: (args) => handler.call(owner, parse(args)) };
}
