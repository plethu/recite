import type { Comparison } from "../../../tools/content.ts";
import { text } from "../../content/messages.ts";

// Every tool's section is in the page, so readers without script and anything that reads the HTML
// get the whole comparison; src/client/tabs.ts turns the sections into tabs.
export function ToolComparison({ comparisons }: { comparisons: Comparison[] }) {
  return (
    <section id="compare" class="tool-comparison" aria-labelledby="tools-heading" data-tabs>
      <h2 id="tools-heading">{text("landing.compare.title")}</h2>
      {comparisons.map(({ id, name, html }) => (
        <div class="tool-panel" id={id} data-tab-panel>
          <h3>{name}</h3>
          <div dangerouslySetInnerHTML={{ __html: html }} />
        </div>
      ))}
      <p class="compare-link">
        <a href="/reference/support/#known-limits">{text("landing.compare.link")}</a>
      </p>
    </section>
  );
}
