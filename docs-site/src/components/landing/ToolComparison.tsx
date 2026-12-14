import type { Comparison } from "../../../tools/content.ts";
import { text } from "../../content/messages.ts";

// The tab row stays hidden until src/client/tabs.ts shows it and makes the sections its panels, so
// without script every tool reads as a headed section. Every panel is in the HTML either way.
export function ToolComparison({ comparisons }: { comparisons: Comparison[] }) {
  return (
    <section id="compare" class="tool-comparison" aria-labelledby="tools-heading">
      <h2 id="tools-heading">{text("landing.compare.title")}</h2>
      <div role="tablist" aria-labelledby="tools-heading" hidden>
        {comparisons.map(({ id, title }, index) => (
          <button
            type="button"
            role="tab"
            id={`${id}-tab`}
            aria-controls={id}
            aria-selected={index === 0 ? "true" : "false"}
            tabindex={index === 0 ? 0 : -1}
          >
            {title}
          </button>
        ))}
      </div>
      {comparisons.map(({ id, title, html }) => (
        <div class="tool-panel" id={id}>
          <h3>{title}</h3>
          <div dangerouslySetInnerHTML={{ __html: html }} />
        </div>
      ))}
      <p class="compare-link">
        <a href="/reference/support/#known-limits">{text("landing.compare.link")}</a>
      </p>
    </section>
  );
}
