import english from "./i18n/en.json";

export function text(name: keyof typeof english) {
  return english[name];
}

/** A message with `{name}` placeholders filled from `values`. */
export function format(name: keyof typeof english, values: Record<string, string | number>) {
  return english[name].replace(/\{(\w+)\}/g, (match, key: string) =>
    key in values ? String(values[key]) : match,
  );
}

/** The messages under `prefix`, by name, for an island's props. */
export function messages<const Name extends string>(prefix: string, names: readonly Name[]) {
  return Object.fromEntries(
    names.map((name) => {
      const key = `${prefix}.${name}`;
      if (!(key in english)) throw new Error(`No message named ${key}.`);
      return [name, english[key as keyof typeof english]];
    }),
  ) as Record<Name, string>;
}
