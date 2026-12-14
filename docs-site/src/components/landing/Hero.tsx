import { text } from "../../content/messages.ts";

/** The playground scene's opening, up to and including its first choice's jump. */
function opening(source: string): string {
  const lines = source.split("\n");
  const choice = lines.findIndex((line) => line.startsWith("?"));
  const jump = lines.findIndex((line, index) => index > choice && line.trim().startsWith("->"));
  if (choice < 0 || jump < 0) {
    throw new Error("The playground scene needs a choice with a jump for the landing excerpt.");
  }
  return lines.slice(0, jump + 1).join("\n");
}

export function LandingHero({ source }: { source: string }) {
  return (
    <div class="hero">
      <div>
        <h1 id="_top" data-pagefind-meta="title" tabindex={-1} data-print={text("landing.title")}>
          {text("landing.title")}
        </h1>
        <p class="lead">{text("landing.lead")}</p>
        <p class="actions">
          <a class="primary" href="/getting-started/first-scene/">
            {text("landing.action.firstScene")}
          </a>
          <a href="#scene-heading">{text("landing.scene.title")}</a>
          <a href="/reference/source-format/">{text("landing.action.sourceFormat")}</a>
        </p>
      </div>
      <figure class="scene-leaf">
        <span class="halftone" aria-hidden="true" />
        <figcaption>shop.recite</figcaption>
        <pre>{opening(source)}</pre>
      </figure>
    </div>
  );
}

// Notices are errata slips; this one sits on the desk above the landing sheet, as Writer's
// banners sit at the top of the sheet they concern.
export function ReleaseNotice() {
  return (
    <aside class="errata" aria-labelledby="release-heading">
      <p class="release">
        <strong class="lead-in" id="release-heading">
          {text("landing.release.label")}
        </strong>{" "}
        {text("landing.release")}
      </p>
      <p class="release-links">
        <a href="/getting-started/install/">{text("landing.release.install")}</a>
        <a href="/reference/support/">{text("landing.release.support")}</a>
      </p>
    </aside>
  );
}
