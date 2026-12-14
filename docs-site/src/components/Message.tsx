import type { Child } from "hono/jsx";
import { text } from "../content/messages.ts";

/** A message whose `{name}` placeholders are filled with markup, such as a link. */
export function Message({
  name,
  parts,
}: {
  name: Parameters<typeof text>[0];
  parts: Record<string, Child>;
}) {
  return (
    <>
      {text(name)
        .split(/\{(\w+)\}/)
        .map((piece, index) => {
          if (index % 2 === 0) return piece;
          if (!(piece in parts)) throw new Error(`Message ${name} has no part named ${piece}.`);
          return parts[piece];
        })}
    </>
  );
}

/** A word that opens its definition in a popover, without script. Each pair names its own anchor so
 * the definition sits under its word wherever anchor positioning is supported. */
export function Term({ id, word, definition }: { id: string; word: string; definition: Child }) {
  return (
    <>
      <button type="button" class="term" popovertarget={id} style={`anchor-name: --${id}`}>
        {word}
      </button>
      <span id={id} class="term-definition" popover="auto" style={`position-anchor: --${id}`}>
        {definition}
      </span>
    </>
  );
}
